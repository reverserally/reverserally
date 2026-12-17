//! Rally checkpoint comparisons use recorded gate events and individual releases.
use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Split {
    pub position: usize,
    pub delta: Option<i64>,
    pub change: Option<i64>,
    pub elapsed: u64,
}

fn ordinal(event: &reverserally_core::race::GateEvent, gates: usize) -> u64 {
    u64::from(event.completed_laps) * gates as u64
        + if event.gate == gates {
            0
        } else {
            event.gate as u64
        }
}

fn elapsed(
    racer: &reverserally_core::race::Race,
    event: &reverserally_core::race::GateEvent,
) -> f64 {
    ((event.tick - racer.start_tick) as f64 - 1. + event.crossing_fraction).max(0.)
}

fn deficit(
    race: &Session,
    driver: usize,
    event: &reverserally_core::race::GateEvent,
) -> Option<i64> {
    let racer = &race.racers[driver];
    let target = ordinal(event, racer.gate_count());
    race.racers
        .iter()
        .enumerate()
        .filter(|(slot, _)| *slot != driver)
        .filter_map(|(_, other)| {
            let peer = crossing(other, target)?;
            // Freeze the record at this driver's arrival, including after finishing.
            (peer.tick < event.tick
                || (peer.tick == event.tick && peer.crossing_fraction <= event.crossing_fraction))
                .then(|| elapsed(other, peer))
        })
        .min_by(f64::total_cmp)
        .map(|best| (elapsed(racer, event) - best).round() as i64)
}

pub(super) fn split(race: &Session, driver: usize) -> Option<Split> {
    let racer = &race.racers[driver];
    let event = racer.events.last()?;
    let target = ordinal(event, racer.gate_count());
    let own = elapsed(racer, event);
    let mut position = 1;
    for (slot, other) in race.racers.iter().enumerate() {
        if slot == driver {
            continue;
        }
        let Some(peer) = other
            .events
            .iter()
            .rev()
            .find(|e| ordinal(e, other.gate_count()) == target)
        else {
            continue;
        };
        let time = elapsed(other, peer);
        if time < own || (time == own && slot < driver) {
            position += 1;
        }
    }
    let delta = deficit(race, driver, event);
    let previous = racer
        .events
        .iter()
        .rev()
        .nth(1)
        .and_then(|event| deficit(race, driver, event));
    Some(Split {
        position,
        delta,
        change: delta.zip(previous).map(|(now, before)| now - before),
        // Match the stage clock shown in TIME, including the final crossing.
        elapsed: event.tick - racer.start_tick,
    })
}

pub(super) fn label(split: Option<&Split>) -> (String, [u8; 3]) {
    match split.and_then(|s| s.delta) {
        Some(delta) => (
            format!(
                "{}{:.2}",
                if delta < 0 { "-" } else { "" },
                delta.unsigned_abs() as f64 / 100.
            ),
            if delta < 0 {
                PURPLE
            } else {
                match split.and_then(|s| s.change) {
                    Some(change) if change < 0 => GREEN,
                    Some(change) if change > 0 => RED,
                    _ => WHITE,
                }
            },
        ),
        None => (
            split.map_or_else(|| "--.--".into(), |s| time(s.elapsed)),
            WHITE,
        ),
    }
}

/// Keep the stage board anchored to a local human even when the camera follows AI.
pub(super) fn reference(ai: &[bool], viewed: usize) -> (usize, bool) {
    let humans: Vec<_> = ai
        .iter()
        .enumerate()
        .filter_map(|(i, ai)| (!ai).then_some(i))
        .collect();
    (humans.first().copied().unwrap_or(viewed), humans.len() > 1)
}

fn crossing(
    racer: &reverserally_core::race::Race,
    target: u64,
) -> Option<&reverserally_core::race::GateEvent> {
    racer
        .events
        .iter()
        .rev()
        .find(|e| ordinal(e, racer.gate_count()) == target)
}

/// Every timed row compares the same checkpoint on the same lap. Missing times
/// stay below all timed drivers, including the reference driver.
pub(super) fn order(race: &Session, reference: usize, fixed: bool) -> Vec<usize> {
    let mut order: Vec<_> = (0..race.racers.len()).collect();
    order.sort_by_key(|&i| (race.racers[i].start_tick, i));
    if fixed {
        return order;
    }
    let racer = &race.racers[reference];
    let Some(event) = racer.events.last() else {
        return order;
    };
    let target = ordinal(event, racer.gate_count());
    order.sort_by(|&a, &b| {
        let ra = &race.racers[a];
        let rb = &race.racers[b];
        match (crossing(ra, target), crossing(rb, target)) {
            (Some(ae), Some(be)) => (ae.tick - ra.start_tick)
                .cmp(&(be.tick - rb.start_tick))
                .then_with(|| ae.crossing_fraction.total_cmp(&be.crossing_fraction))
                .then(a.cmp(&b)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => ra.start_tick.cmp(&rb.start_tick).then(a.cmp(&b)),
        }
    });
    order
}

pub(super) fn reached_reference(race: &Session, driver: usize, reference: usize) -> bool {
    let racer = &race.racers[reference];
    racer.events.last().is_some_and(|event| {
        crossing(&race.racers[driver], ordinal(event, racer.gate_count())).is_some()
    })
}

pub(super) fn progress(sim: &Simulation) -> Option<String> {
    let race = sim.race.as_ref().filter(|r| r.rally)?;
    human_progress(race, &sim.bridge.ai)
}

fn human_progress(race: &Session, ai: &[bool]) -> Option<String> {
    let humans: Vec<_> = race
        .racers
        .iter()
        .enumerate()
        .filter(|(i, _)| !ai[*i])
        .map(|(_, r)| r)
        .collect();
    let selected = humans
        .iter()
        .filter(|r| r.started && !r.ended())
        .min_by_key(|r| r.start_tick)
        .or_else(|| {
            humans
                .iter()
                .filter(|r| !r.started)
                .min_by_key(|r| r.start_tick)
        })
        .or_else(|| humans.iter().max_by_key(|r| r.start_tick))?;
    Some(format!(
        "{}/{}",
        (selected.lap_ticks.len() as u32 + 1).min(race.target_laps),
        race.target_laps
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stage() -> Session {
        let mut race = super::super::tests::race(3);
        race.rally = true;
        for (i, r) in race.racers.iter_mut().enumerate() {
            r.schedule_stage_start(i as u64 * 300);
            r.started = true;
        }
        race
    }
    fn gate(race: &mut Session, driver: usize, tick: u64, lap: u32) {
        race.racers[driver]
            .events
            .push(reverserally_core::race::GateEvent {
                tick,
                gate: 1,
                completed_laps: lap,
                crossing_fraction: 0.5,
            });
    }
    #[test]
    fn rally_checkpoint_ranks_and_signed_deltas_use_release_times_and_preserve_improvements() {
        let mut race = stage();
        assert!(split(&race, 0).is_none());
        gate(&mut race, 0, 1000, 0);
        assert_eq!(
            split(&race, 0),
            Some(Split {
                position: 1,
                delta: None,
                change: None,
                elapsed: 1000
            })
        );
        gate(&mut race, 1, 1077, 0);
        let improved = split(&race, 1).unwrap();
        assert_eq!(
            improved,
            Split {
                position: 1,
                delta: Some(-223),
                change: None,
                elapsed: 777
            }
        );
        assert_eq!(label(Some(&improved)), ("-2.23".into(), PURPLE));
        assert_eq!(split(&race, 0).unwrap().position, 2);
        gate(&mut race, 2, 1722, 0);
        let slower = split(&race, 2).unwrap();
        assert_eq!(
            slower,
            Split {
                position: 3,
                delta: Some(345),
                change: None,
                elapsed: 1122
            }
        );
        assert_eq!(label(Some(&slower)), ("3.45".into(), WHITE));
        assert_eq!(split(&race, 1).unwrap(), improved);
        let restored: Session =
            serde_json::from_value(serde_json::to_value(&race).unwrap()).unwrap();
        assert_eq!(split(&restored, 1), Some(improved));
        race.racers[1].events.clear();
        assert!(split(&race, 1).is_none());
        assert_eq!(split(&race, 0).unwrap().position, 1);
    }

    #[test]
    fn rally_order_uses_the_players_checkpoint_and_keeps_missing_times_below_them() {
        let mut race = stage();
        gate(&mut race, 0, 1000, 0);
        gate(&mut race, 1, 1400, 0);
        assert_eq!(order(&race, 1, false), [0, 1, 2]);
        race.racers[0]
            .events
            .push(reverserally_core::race::GateEvent {
                tick: 1900,
                gate: 2,
                completed_laps: 1,
                crossing_fraction: 0.5,
            });
        assert_eq!(order(&race, 1, false), [0, 1, 2]);
        assert!(!reached_reference(&race, 2, 1));
        gate(&mut race, 2, 1600, 0);
        assert_eq!(order(&race, 1, false), [0, 2, 1]);
        race.racers[1]
            .events
            .push(reverserally_core::race::GateEvent {
                tick: 2000,
                gate: 2,
                completed_laps: 1,
                crossing_fraction: 0.5,
            });
        assert_eq!(order(&race, 1, false), [1, 0, 2]);
        assert!(!reached_reference(&race, 2, 1));
        let restored: Session =
            serde_json::from_value(serde_json::to_value(&race).unwrap()).unwrap();
        assert_eq!(order(&restored, 1, false), [1, 0, 2]);
        race.racers[1].events.pop();
        assert_eq!(order(&race, 1, false), [0, 2, 1]);
    }
}
