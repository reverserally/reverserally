//! Bounded tick snapshots. Historical evidence lives in the recording journal.
//! Ordinary replays store `super::stored::Snapshot`; complete traces and live
//! rewind keep this live snapshot, bound to the build that wrote them.
use super::*;
use anyhow::Context;
use reverserally_engine::{
    physics::world::World,
    recording::{
        Schema,
        history::{Driver, History},
    },
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub(super) state: Session,
    pub(super) laps: Vec<usize>,
    pub(super) gates: Vec<usize>,
    pub(super) events: usize,
}

/// One self-contained multiplayer image. Tuple order matters: a crossing
/// appends to the journal after the tick snapshot, without moving the other
/// drivers' data or any earlier crossings in the acknowledged XOR baseline.
#[derive(Serialize, Deserialize)]
pub(crate) struct NetworkSnapshot(Snapshot, Vec<Crossing>);

/// Slot, tick, gate, completed laps and crossing fraction. The roster already
/// carries the driver IDs. Tuples avoid repeating field names for every gate.
#[derive(Serialize, Deserialize)]
struct Crossing(usize, u64, usize, u32, f64);

impl NetworkSnapshot {
    pub(crate) fn capture(session: &Session) -> Result<Self> {
        let mut journal = Vec::with_capacity(session.events.len());
        for PlayerGateEvent { player, event } in &session.events {
            let slot = session
                .ids
                .iter()
                .position(|id| id == player)
                .context("Unknown race driver")?;
            journal.push(Crossing(
                slot,
                event.tick,
                event.gate,
                event.completed_laps,
                event.crossing_fraction,
            ));
        }
        Ok(Self(tick_snapshot(session), journal))
    }

    pub(crate) fn restore(self, ids: &[String]) -> Result<Session> {
        let Self(snapshot, journal) = self;
        ensure!(
            snapshot.state.ids == ids
                && snapshot.state.racers.len() == ids.len()
                && snapshot.events == journal.len(),
            "Network race journal differs"
        );
        let mut history = History {
            ids: ids.to_vec(),
            drivers: snapshot
                .state
                .racers
                .iter()
                .map(|r| Driver {
                    start_tick: r.start_tick,
                    ..Driver::default()
                })
                .collect(),
            events: Vec::with_capacity(journal.len()),
        };
        for Crossing(slot, tick, gate, completed_laps, crossing_fraction) in journal {
            let racer = snapshot
                .state
                .racers
                .get(slot)
                .context("Unknown network race slot")?;
            let laps =
                history.drivers[slot].lap_ticks.len() + usize::from(gate == racer.gates.len());
            ensure!(
                (1..=racer.gates.len()).contains(&gate) && completed_laps as usize == laps,
                "Invalid network race crossing"
            );
            history.append(&[PlayerGateEvent {
                player: ids[slot].clone(),
                event: GateEvent {
                    tick,
                    gate,
                    completed_laps,
                    crossing_fraction,
                },
            }])?;
        }
        restore_snapshot(Some(snapshot), None, &history, ids)?.context("Missing network race")
    }
}

/// The image `schema` records of this tick: ordinary replays store the race as
/// `stored::Snapshot`, complete traces and live rewind as the live snapshot.
pub fn image(schema: &Schema, world: &World, race: &Option<Session>) -> Result<Vec<u8>> {
    if schema.is_view() {
        schema.capture(world, &super::stored::snapshot(race))
    } else {
        schema.capture(world, &snapshot(race))
    }
}

impl Race {
    fn without_history(&self) -> Self {
        Self {
            prequalified: self.prequalified,
            started: self.started,
            start_tick: self.start_tick,
            flagged: self.flagged,
            dnf: self.dnf,
            retired: self.retired,
            target_laps: self.target_laps,
            lap_ticks: LapTimes::default(),
            events: Vec::new(),
            elapsed_ticks: self.elapsed_ticks,
            next_gate: self.next_gate,
            gates: self.gates.clone(),
            reversed: self.reversed,
            lap_start: self.lap_start,
            full_laps_only: self.full_laps_only,
            fuel_sample: self.fuel_sample.clone(),
            checkpoint_feedback: self.checkpoint_feedback.clone(),
            penalise: self.penalise,
            penalties: self.penalties.clone(),
            rolling: self.rolling,
            ordinary_lap: self.ordinary_lap.clone(),
            boosts: Vec::new(),
        }
    }
}

pub fn snapshot(race: &Option<Session>) -> Option<Snapshot> {
    race.as_ref().map(tick_snapshot)
}

fn tick_snapshot(r: &Session) -> Snapshot {
    Snapshot {
        state: Session {
            rally: r.rally,
            staggered_qualifying: r.staggered_qualifying,
            session_ended: r.session_ended,
            qualifying_finish_tick: r.qualifying_finish_tick,
            winner_finish_tick: r.winner_finish_tick,
            qualifying: r.qualifying,
            qualifying_grid: r.qualifying_grid.clone(),
            ids: r.ids.clone(),
            racers: r.racers.iter().map(Race::without_history).collect(),
            finish_order: r.finish_order.clone(),
            events: Vec::new(),
            elapsed_ticks: r.elapsed_ticks,
            minutes: r.minutes,
            final_lap_target: r.final_lap_target,
            kilometer_distance: r.kilometer_distance.clone(),
            terminal_damage: r.terminal_damage,
        },
        laps: r.racers.iter().map(|r| r.lap_ticks.len()).collect(),
        gates: r.racers.iter().map(|r| r.events.len()).collect(),
        events: r.events.len(),
    }
}

/// JSON observations are useful in test diagnostics, never live capture.
pub fn capture(race: &Option<Session>) -> Result<Value> {
    Ok(serde_json::to_value(snapshot(race))?)
}

/// The JSON of what an ordinary replay stores, for test diagnostics.
#[cfg(test)]
pub fn capture_stored(race: &Option<Session>) -> Result<Value> {
    Ok(serde_json::to_value(super::stored::snapshot(race))?)
}

pub fn history(race: &Option<Session>) -> Result<History> {
    race.as_ref().map_or(Ok(History::default()), |race| {
        Ok(History {
            ids: race.ids.clone(),
            drivers: race
                .racers
                .iter()
                .map(|r| Driver {
                    start_tick: r.start_tick,
                    lap_ticks: r.lap_ticks.to_vec(),
                    events: r.events.clone(),
                })
                .collect(),
            events: race.events.clone(),
        })
    })
}

/// A recorded tick's race from a reader of `schema`: ordinary replays store
/// `stored::Snapshot`, complete traces the live snapshot.
pub fn restore_recorded(
    schema: &Schema,
    value: Value,
    previous: Option<Session>,
    history: &History,
    ids: &[String],
) -> Result<Option<Session>> {
    if schema.is_view() {
        restore_stored(value, previous, history, ids)
    } else {
        restore(value, previous, history, ids)
    }
}

/// An ordinary replay's race at one tick.
pub fn restore_stored(
    value: Value,
    previous: Option<Session>,
    history: &History,
    ids: &[String],
) -> Result<Option<Session>> {
    let stored: Option<super::stored::Snapshot> =
        serde_json::from_value(value).context("Invalid recorded race state")?;
    restore_snapshot(
        stored.map(super::stored::Snapshot::restore),
        previous,
        history,
        ids,
    )
}

/// Reuse validated history during consecutive playback; append only new entries.
pub fn restore(
    value: Value,
    previous: Option<Session>,
    history: &History,
    ids: &[String],
) -> Result<Option<Session>> {
    restore_snapshot(serde_json::from_value(value)?, previous, history, ids)
}

fn restore_snapshot(
    snapshot: Option<Snapshot>,
    previous: Option<Session>,
    history: &History,
    ids: &[String],
) -> Result<Option<Session>> {
    let Some(Snapshot {
        mut state,
        laps,
        gates,
        events,
    }) = snapshot
    else {
        ensure!(history.ids.is_empty(), "Missing recorded race state");
        return Ok(None);
    };
    ensure!(
        state.ids == ids
            && state.ids == history.ids
            && state.racers.len() == history.drivers.len()
            && laps.len() == state.racers.len()
            && gates.len() == laps.len()
            && events == history.events.len(),
        "Race journal snapshot differs"
    );
    ensure!(
        state.events.is_empty()
            && state
                .racers
                .iter()
                .all(|r| r.events.is_empty() && r.lap_ticks.is_empty()),
        "Tick snapshot must not contain race history"
    );
    let mut previous = previous
        .filter(|r| r.ids == state.ids && r.elapsed_ticks.abs_diff(state.elapsed_ticks) <= 1);
    if let Some(old) = &previous {
        ensure!(
            old.rally == state.rally
                && old.staggered_qualifying == state.staggered_qualifying
                && old.qualifying == state.qualifying
                && old.minutes == state.minutes
                && old
                    .racers
                    .iter()
                    .zip(&state.racers)
                    .all(|(a, b)| a.prequalified == b.prequalified
                        && a.gates == b.gates
                        && a.reversed == b.reversed
                        && a.full_laps_only == b.full_laps_only),
            "Recorded race rules changed during playback"
        );
    }
    let validation = previous
        .as_ref()
        .map(|old| Validation::new(old, history))
        .transpose()?;
    for (i, (r, source)) in state.racers.iter_mut().zip(&history.drivers).enumerate() {
        ensure!(
            r.start_tick == source.start_tick
                && laps[i] == source.lap_ticks.len()
                && gates[i] == source.events.len(),
            "Race journal driver lengths differ"
        );
        if let Some(old) = &mut previous {
            r.lap_ticks = std::mem::take(&mut old.racers[i].lap_ticks);
            r.events = std::mem::take(&mut old.racers[i].events);
        }
        r.lap_ticks.truncate(laps[i]);
        r.events.truncate(gates[i]);
        r.lap_ticks
            .extend_from_slice(&source.lap_ticks[r.lap_ticks.len()..]);
        for event in &source.events[r.events.len()..] {
            r.events.push(event.clone());
        }
    }
    if let Some(old) = &mut previous {
        state.events = std::mem::take(&mut old.events);
    }
    state.events.truncate(events);
    for event in &history.events[state.events.len()..] {
        state.events.push(event.clone());
    }
    state.validate_recorded(&history.ids, validation.as_ref())?;
    Ok(Some(state))
}

/// Reuse selected history buffers against the immutable, locally produced parked future.
/// Only removed/appended suffixes are visited; cancellation still owns the full parked race.
pub fn restore_parked(
    value: Value,
    previous: &mut Option<Session>,
    parked: &Option<Session>,
) -> Result<Option<Session>> {
    if value.is_null() {
        ensure!(parked.is_none(), "Missing rewind race");
        return Ok(None);
    }
    let Snapshot {
        mut state,
        laps,
        gates,
        events,
    } = serde_json::from_value(value)?;
    let parked = parked.as_ref().context("Missing parked race")?;
    ensure!(
        state.ids == parked.ids
            && state.racers.len() == parked.racers.len()
            && state.racers.len() == laps.len()
            && laps.len() == gates.len()
            && events <= parked.events.len()
            && state.elapsed_ticks <= parked.elapsed_ticks
            && state.events.is_empty()
            && state
                .racers
                .iter()
                .all(|r| r.events.is_empty() && r.lap_ticks.is_empty()),
        "Invalid rewind race history"
    );
    ensure!(same_rules(&state, parked), "Rewind race rules changed");
    for (i, r) in state.racers.iter().enumerate() {
        let source = &parked.racers[i];
        ensure!(
            (!r.prequalified || (laps[i] == source.lap_ticks.len()
                && gates[i] == source.events.len() && r.elapsed_ticks == source.elapsed_ticks))
                && laps[i] <= source.lap_ticks.len()
                && gates[i] <= source.events.len()
                && source.events[..gates[i]].last().is_none_or(|e|
                    e.tick <= r.elapsed_ticks && e.completed_laps <= laps[i] as u32),
            "Invalid rewind driver history"
        );
    }
    // Parked histories are produced in tick/lap order. Validate the selected
    // boundary even when retained entries were already checked at a later tick.
    ensure!(
        parked.events[..events]
            .last()
            .is_none_or(|e| e.event.tick <= state.elapsed_ticks),
        "Rewind race history exceeds selected clock"
    );
    let reusable = previous
        .as_ref()
        .is_some_and(|old| old.ids == state.ids && same_rules(old, &state));
    let validation = if reusable {
        Some(Validation::parked(
            previous.as_ref().unwrap(),
            parked,
            &laps,
        )?)
    } else {
        None
    };
    let mut old = if reusable { previous.take() } else { None };
    let old_lengths = old.as_ref().map(|r| {
        (
            r.racers
                .iter()
                .map(|r| (r.lap_ticks.len(), r.events.len()))
                .collect::<Vec<_>>(),
            r.events.len(),
        )
    });
    let elapsed = state.elapsed_ticks;
    for (i, r) in state.racers.iter_mut().enumerate() {
        if let Some(old) = &mut old {
            r.lap_ticks = std::mem::take(&mut old.racers[i].lap_ticks);
            r.events = std::mem::take(&mut old.racers[i].events);
        }
        r.lap_ticks
            .resize_prefix(&parked.racers[i].lap_ticks, laps[i]);
        resize_prefix(&mut r.events, &parked.racers[i].events, gates[i]);
        // Snapshots carry no boosted laps: keep the parked ones up to here.
        r.boosts = parked.racers[i].boosts.clone();
        r.boosts.retain(|boost| *boost <= elapsed);
    }
    if let Some(old) = &mut old {
        state.events = std::mem::take(&mut old.events);
    }
    resize_prefix(&mut state.events, &parked.events, events);
    if let Err(error) = state.validate_recorded(&parked.ids, validation.as_ref()) {
        // Rejected selections must preserve the caller's previously displayed race.
        if let Some(mut old) = old {
            let (lengths, events) = old_lengths.unwrap();
            for (i, r) in old.racers.iter_mut().enumerate() {
                r.lap_ticks = std::mem::take(&mut state.racers[i].lap_ticks);
                r.events = std::mem::take(&mut state.racers[i].events);
                r.lap_ticks
                    .resize_prefix(&parked.racers[i].lap_ticks, lengths[i].0);
                resize_prefix(&mut r.events, &parked.racers[i].events, lengths[i].1);
            }
            old.events = std::mem::take(&mut state.events);
            resize_prefix(&mut old.events, &parked.events, events);
            *previous = Some(old);
        }
        return Err(error);
    }
    Ok(Some(state))
}

fn resize_prefix<T: Clone>(selected: &mut Vec<T>, source: &[T], length: usize) {
    selected.truncate(length);
    selected.extend_from_slice(&source[selected.len()..length]);
}

fn same_rules(a: &Session, b: &Session) -> bool {
    a.rally == b.rally
        && a.staggered_qualifying == b.staggered_qualifying
        && a.qualifying == b.qualifying
        && a.minutes == b.minutes
        && a.qualifying_grid == b.qualifying_grid
        && a.kilometer_distance == b.kilometer_distance
        && a.racers.len() == b.racers.len()
        && a.racers.iter().zip(&b.racers).all(|(a, b)| {
            a.prequalified == b.prequalified
                && a.gates == b.gates
                && a.reversed == b.reversed
                && a.full_laps_only == b.full_laps_only
        })
}

/// Previously validated prefixes let ordinary playback validate only appended evidence.
pub(super) struct Validation {
    pub gate_counts: Vec<usize>,
    pub events: usize,
    pub lap_sums: Vec<u64>,
    pub final_lap_target: Option<u32>,
    pub targets: Vec<u32>,
    pub finish_order: Vec<usize>,
}
impl Validation {
    fn parked(old: &Session, parked: &Session, laps: &[usize]) -> Result<Self> {
        Ok(Self {
            gate_counts: old.racers.iter().map(|r| r.events.len()).collect(),
            events: old.events.len(),
            lap_sums: old
                .racers
                .iter()
                .zip(&parked.racers)
                .zip(laps)
                .map(|((r, source), &length)| {
                    if length >= r.lap_ticks.len() {
                        source.lap_ticks[r.lap_ticks.len()..length]
                            .iter()
                            .try_fold(r.lap_start - r.start_tick, |sum, &lap| sum.checked_add(lap))
                    } else {
                        r.lap_ticks[length..]
                            .iter()
                            .try_fold(r.lap_start - r.start_tick, |sum, &lap| sum.checked_sub(lap))
                    }
                    .context("Invalid rewind lap clock")
                })
                .collect::<Result<_>>()?,
            final_lap_target: old.final_lap_target,
            targets: old.racers.iter().map(|r| r.target_laps).collect(),
            finish_order: old.finish_order.clone(),
        })
    }
    fn new(old: &Session, history: &History) -> Result<Self> {
        Ok(Self {
            gate_counts: old.racers.iter().map(|r| r.events.len()).collect(),
            events: old.events.len(),
            lap_sums: old
                .racers
                .iter()
                .zip(&history.drivers)
                .map(|(r, h)| {
                    if h.lap_ticks.len() >= r.lap_ticks.len() {
                        h.lap_ticks[r.lap_ticks.len()..]
                            .iter()
                            .try_fold(r.lap_start - r.start_tick, |sum, &lap| sum.checked_add(lap))
                    } else {
                        r.lap_ticks[h.lap_ticks.len()..]
                            .iter()
                            .try_fold(r.lap_start - r.start_tick, |sum, &lap| sum.checked_sub(lap))
                    }
                    .context("Invalid recorded lap clock")
                })
                .collect::<Result<_>>()?,
            final_lap_target: old.final_lap_target,
            targets: old.racers.iter().map(|r| r.target_laps).collect(),
            finish_order: old.finish_order.clone(),
        })
    }
}
