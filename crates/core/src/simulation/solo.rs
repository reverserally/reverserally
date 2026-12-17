//! Precompute the AI field on its own copy of the flying qualifying start.
use crate::{
    bridge::{Bridge, Frame},
    race::{FINISH_TIMEOUT_TICKS, RALLY_LAP_LIMIT_TICKS, Session},
};
use anyhow::Result;
use reverserally_engine::session::{Session as Native, metadata::LaunchOptions};

pub fn qualify(live: &mut Session, bridge: &Bridge, launch: &LaunchOptions) -> Result<()> {
    let ai = &bridge.ai[..live.racers.len()];
    if !ai.contains(&true) {
        return Ok(());
    }

    let mut world = Native::solo_qualifying_world(bridge.world()?);
    let mut scratch = live.clone();
    for (racer, &is_ai) in scratch.racers.iter_mut().zip(ai) {
        racer.dnf = !is_ai;
    }
    // A lap-limited field may never reach its first finisher on a bad AI line.
    let limit = live.minutes.map_or(
        u64::from(live.target_laps) * RALLY_LAP_LIMIT_TICKS,
        |minutes| u64::from(minutes) * 6000 + FINISH_TIMEOUT_TICKS,
    );
    let mut before = Frame::from_world(&world)?;
    while !scratch.complete() && world.tick < limit {
        let context = scratch.ai_context_typed(world.tick);
        for (slot, position) in Native::advance_solo_qualifying(&mut world, launch, &context)? {
            before.cars[slot].values[..3].copy_from_slice(&position.map(f64::from));
        }
        let after = Frame::from_world(&world)?;
        scratch.observe(world.tick, &before, &after);
        // Only the individual histories are copied into the live session.
        scratch.events.clear();
        before = after;
    }

    for ((live, mut result), &is_ai) in live.racers.iter_mut().zip(scratch.racers).zip(ai) {
        if is_ai {
            result.dnf |= !result.ended();
            result.prequalified = true;
            *live = result;
        }
    }
    if live.complete() {
        live.finish_order = live.qualifying_order();
    }
    live.validate(&live.ids)
}
