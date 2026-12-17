//! Live classification from observed checkpoints and grid order.
use super::Standing;
use reverserally_core::race::Session;
use reverserally_engine::settings::HudPositions;

pub(super) fn ordered(
    race: Option<&Session>,
    standings: &[Standing],
    positions: HudPositions,
) -> Vec<usize> {
    if let Some(race) = race.filter(|r| r.qualifying) {
        return race.qualifying_order();
    }
    let mut order: Vec<_> = (0..standings.len()).collect();
    order.sort_by(|&a, &b| {
        let finish = race.and_then(|r| r.finish_order.iter().position(|&i| i == a));
        let other_finish = race.and_then(|r| r.finish_order.iter().position(|&i| i == b));
        if let (Some(a), Some(b)) = (finish, other_finish) {
            return a.cmp(&b);
        }
        // A lapped finisher can take the flag before a car farther ahead.
        // Compare their progress until both have a recorded finish position.
        if let Some(race) = race {
            let dnf = race.racers[a].dnf.cmp(&race.racers[b].dnf);
            if !dnf.is_eq() {
                return dnf;
            }
            if positions == HudPositions::Checkpoint {
                let ra = &race.racers[a];
                let rb = &race.racers[b];
                let progress = |r: &reverserally_core::race::Race| {
                    r.events
                        .last()
                        .map_or(0, |e| event_progress(e, r.gate_count()))
                };
                let rank = progress(rb).cmp(&progress(ra));
                if !rank.is_eq() {
                    return rank;
                }
                if let (Some(ea), Some(eb)) = (ra.events.last(), rb.events.last()) {
                    return ea
                        .tick
                        .cmp(&eb.tick)
                        .then_with(|| ea.crossing_fraction.total_cmp(&eb.crossing_fraction))
                        .then(a.cmp(&b));
                }
            }
        }
        standings[b]
            .laps
            .cmp(&standings[a].laps)
            .then_with(|| {
                if standings[a].laps == 0 {
                    return standings[a].position.cmp(&standings[b].position);
                }
                if race.is_none() {
                    return a.cmp(&b);
                }
                let crossing = |i: usize| {
                    race.unwrap().racers[i]
                        .events
                        .iter()
                        .rev()
                        .find(|e| e.gate == race.unwrap().racers[i].gate_count())
                        .unwrap()
                };
                let ea = crossing(a);
                let eb = crossing(b);
                ea.tick
                    .cmp(&eb.tick)
                    .then_with(|| ea.crossing_fraction.total_cmp(&eb.crossing_fraction))
            })
            .then(a.cmp(&b))
    });
    order
}

/// Finish events already include the newly completed lap.
pub fn event_progress(event: &reverserally_core::race::GateEvent, gates: usize) -> u64 {
    u64::from(event.completed_laps) * gates as u64
        + if event.gate == gates {
            0
        } else {
            event.gate as u64
        }
}
