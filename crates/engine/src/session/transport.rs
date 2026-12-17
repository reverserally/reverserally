//! Typed in-process stepping. JSON adapters remain at the diagnostic boundary.
use super::{
    observation::{Frame, InputFrame},
    particles,
    scene::Scene,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;

/// Slot-indexed simulation evidence. Stable names are shared across ticks and
/// expanded only when a diagnostic consumer serializes the event.
#[derive(Clone, Debug)]
pub struct Applied {
    pub tick: u64,
    pub ids: Arc<[String]>,
    pub decisions: Vec<Option<crate::physics::step::Decision>>,
    pub contacts: Vec<(usize, usize)>,
    pub context: Option<RaceContext>,
    pub recover: Vec<usize>,
    pub auto_recover: Vec<usize>,
    pub recovery_positions: Vec<(usize, [f32; 3])>,
}

impl Applied {
    pub fn diagnostic(&self) -> Value {
        let decisions: serde_json::Map<_, _> = self
            .ids
            .iter()
            .cloned()
            .zip(
                self.decisions
                    .iter()
                    .map(|d| serde_json::to_value(d).unwrap()),
            )
            .collect();
        let contacts: Vec<_> = self
            .contacts
            .iter()
            .map(|&(a, b)| json!({"participants":[self.ids[a],self.ids[b]]}))
            .collect();
        let mut value = json!({"tick":self.tick,"decisions":decisions,"contacts":contacts,"context":self.context});
        for (name, slots) in [
            ("recover", &self.recover),
            ("auto_recover", &self.auto_recover),
        ] {
            if !slots.is_empty() {
                value[name] = json!(slots.iter().map(|&i| &self.ids[i]).collect::<Vec<_>>());
            }
        }
        if !self.recovery_positions.is_empty() {
            value["recovery_positions"] = self
                .recovery_positions
                .iter()
                .map(|&(i, p)| (self.ids[i].clone(), json!(p)))
                .collect::<serde_json::Map<_, _>>()
                .into();
        }
        value
    }

    /// The AI decisions a diagnostic event recorded, in roster order.
    pub fn recorded_decisions(
        event: &Value,
        ids: &[String],
    ) -> Result<Vec<Option<crate::physics::step::Decision>>> {
        let decisions = event["decisions"]
            .as_object()
            .ok_or_else(|| anyhow::anyhow!("Invalid decision roster"))?;
        ensure!(
            decisions.len() == ids.len() && ids.iter().all(|id| decisions.contains_key(id)),
            "Recorded decision IDs differ"
        );
        ids.iter()
            .map(|id| Ok(serde_json::from_value(decisions[id].clone())?))
            .collect()
    }

    /// Conservatively charge shared roster storage in each queued event too.
    pub(crate) fn allocated_bytes(&self) -> usize {
        use std::mem::size_of;
        self.ids.len() * size_of::<String>()
            + self.ids.iter().map(String::capacity).sum::<usize>()
            + self.decisions.capacity() * size_of::<Option<crate::physics::step::Decision>>()
            + self
                .decisions
                .iter()
                .flatten()
                .map(|d| {
                    d.before.as_ref().map_or(0, String::capacity)
                        + d.writes
                            .as_ref()
                            .map_or(0, |v| v.capacity() * size_of::<(usize, u8)>())
                })
                .sum::<usize>()
            + self.contacts.capacity() * size_of::<(usize, usize)>()
            + (self.recover.capacity() + self.auto_recover.capacity()) * size_of::<usize>()
            + self.recovery_positions.capacity() * size_of::<(usize, [f32; 3])>()
            + self.context.as_ref().map_or(0, |c| {
                c.completed.capacity() * size_of::<u16>()
                    + c.finished.capacity()
                    + c.dnf.capacity()
                    + c.start_hold.as_ref().map_or(0, Vec::capacity)
            })
    }
}

impl Serialize for Applied {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        self.diagnostic().serialize(serializer)
    }
}

fn is_false(value: &bool) -> bool {
    !value
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RaceContext {
    pub tick: u64,
    pub laps: u16,
    pub completed: Vec<u16>,
    /// Checkpoints each car has passed on its current lap. AI catch-up times
    /// gaps with them; it accepts none only before any lap is completed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gates: Vec<u16>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub timed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub finished: Vec<bool>,
    /// Retired slots are included in finished but did not cross the finish line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dnf: Vec<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_hold: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controllers: Vec<u8>,
    /// Only blue flags read this context. A race without AI or network
    /// controllers keeps its native lap horizon, so it sends positions this
    /// way rather than as an AI context.
    #[serde(default, skip_serializing_if = "is_false")]
    pub progress_only: bool,
}

pub struct StepRequest<'a> {
    pub id: u64,
    pub tick: u64,
    pub generation: u64,
    pub controls: &'a [InputFrame],
    pub race_context: Option<&'a RaceContext>,
    pub recover: &'a [String],
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TerrainDelta {
    pub schema: String,
    pub generation: u64,
    pub tick: u64,
    pub from_tick: u64,
    pub changes: Vec<[u64; 3]>,
}

impl TerrainDelta {
    pub fn validate(&self, generation: u64, from: u64, tick: u64) -> Result<()> {
        ensure!(
            self.schema == "combined-material-v2",
            "Unknown terrain schema"
        );
        ensure!(
            self.generation == generation && self.tick == tick,
            "Stale terrain packet"
        );
        ensure!(
            tick > from && self.from_tick == from,
            "Discontinuous terrain packet"
        );
        let mut last = from + 1;
        for &[at, index, material] in &self.changes {
            ensure!(
                at >= last
                    && at <= tick
                    && index < crate::terrain_data::MAX_SURFACE_CELLS as u64
                    && material < 48,
                "Invalid terrain change"
            );
            last = at;
        }
        Ok(())
    }
}

pub struct StepBatch<T> {
    pub id: u64,
    pub protocol: u64,
    pub generation: u64,
    pub tick: u64,
    pub states: Vec<T>,
    /// Post-step GR2 boundary samples for live lap collection, not replay state.
    pub excursions: Vec<Option<[bool; super::observation::MAX_PLAYERS]>>,
    /// Post-step tyre grip of every car for live lap collection, not replay
    /// state.
    pub grip: Vec<[crate::physics::tyres::Grip; super::observation::MAX_PLAYERS]>,
    /// Diagnostic evidence is retained for recording and independent regeneration.
    pub events: Vec<Applied>,
    pub terrain: TerrainDelta,
    pub scene: Scene,
    pub scene_previous: Scene,
    pub particles: particles::Frame,
}

/// Owned observations for a fresh transport over an already admitted world.
/// Large maps and scene snapshots never pass through a JSON tree on rewind.
pub struct InitialState {
    pub frame: Frame,
    pub material: Vec<u8>,
    pub scene: Scene,
    pub scene_previous: Scene,
    pub particles: particles::Frame,
}

impl StepBatch<Value> {
    /// The batch as a diagnostic JSON document, its states as diagnostic frames.
    pub fn into_packet(self) -> Value {
        json!({"id":self.id,"protocol":self.protocol,"generation":self.generation,"tick":self.tick,"ok":true,
            "states":self.states,"events":self.events,"terrain":self.terrain,"scene":self.scene,
            "scene_previous":self.scene_previous,"particles":self.particles})
    }
}

/// One request's identity: consecutive IDs and the transport counters the
/// caller expects the session to have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub id: u64,
    pub tick: u64,
    pub generation: u64,
}

impl super::Session {
    pub fn step_native(&mut self, request: StepRequest<'_>) -> Result<StepBatch<Frame>> {
        let parsed = self.claim_step(&request)?;
        self.advance_parsed(
            &parsed,
            request.race_context,
            request.recover,
            None,
            Frame::from_world,
        )
    }

    /// A step for diagnostic tools: complete diagnostic frames and, where
    /// given, recorded AI decisions in place of the controller's.
    pub fn step_diagnostic(
        &mut self,
        request: StepRequest<'_>,
        recorded: Option<&[Vec<Option<crate::physics::step::Decision>>]>,
    ) -> Result<StepBatch<Value>> {
        let parsed = self.claim_step(&request)?;
        self.advance_parsed(
            &parsed,
            request.race_context,
            request.recover,
            recorded,
            super::frame,
        )
    }

    fn claim_step(&mut self, request: &StepRequest<'_>) -> Result<Vec<Vec<[bool; 4]>>> {
        self.claim_request(request.id, request.tick, request.generation)?;
        ensure!(
            (1..=1000).contains(&request.controls.len()),
            "Batch must contain 1..1000 ticks"
        );
        let count = self.world.cars.len();
        request
            .controls
            .iter()
            .map(|frame| {
                frame[..count]
                    .iter()
                    .map(|keys| {
                        ensure!(keys.iter().all(|&v| v <= 1), "Controls must be binary");
                        Ok(keys.map(|v| v != 0))
                    })
                    .collect::<Result<Vec<_>>>()
            })
            .collect()
    }
}
