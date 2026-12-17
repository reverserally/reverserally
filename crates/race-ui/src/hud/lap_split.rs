//! Checkpoint times against the session's fastest full lap at lap start.
use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Split {
    elapsed: u64,
    delta: Option<i64>,
    change: Option<i64>,
}

pub(super) fn enabled(sim: &Simulation) -> bool {
    sim.race.as_ref().is_some_and(|r| r.qualifying) || sim.log.launch.metadata.launch_options.hotlap
}

pub(super) fn update(sim: &Simulation, standings: &mut [Standing]) {
    if !enabled(sim) {
        return;
    }
    for (driver, standing) in standings.iter_mut().enumerate() {
        standing.lap_split = split_against(
            sim.lap_observers(),
            driver,
            sim.current.source_tick,
            sim.log.launch.metadata.launch_options.solo_qualifying,
        );
    }
}

#[cfg(test)]
fn split(racers: &[reverserally_core::race::Race], driver: usize, tick: u64) -> Option<Split> {
    split_against(racers, driver, tick, false)
}

fn split_against(
    racers: &[reverserally_core::race::Race],
    driver: usize,
    tick: u64,
    solo: bool,
) -> Option<Split> {
    let racer = racers.get(driver).filter(|r| !r.prequalified)?;
    let gates = racer.gate_count();
    let events = &racer.events[..racer.events.partition_point(|e| e.tick <= tick)];
    let event = events.last()?;
    let lap = event
        .completed_laps
        .checked_sub(u32::from(event.gate == gates))?;
    // The grid/run-up is never a full-lap reference, in either direction.
    let start = events
        .iter()
        .find(|e| e.gate == gates && e.completed_laps == lap)?;
    let elapsed = event.tick.checked_sub(start.tick)?;
    let reference = racers
        .iter()
        .filter(|r| !solo || r.prequalified)
        .flat_map(|other| {
            let mut previous = None;
            other
                .events
                .iter()
                .filter(|e| {
                    e.gate == gates
                        && (other.prequalified
                            || e.tick < start.tick
                            || (e.tick == start.tick
                                && e.crossing_fraction <= start.crossing_fraction))
                })
                .filter_map(move |end| {
                    let begin: &reverserally_core::race::GateEvent = previous.replace(end)?;
                    (begin.completed_laps + 1 == end.completed_laps)
                        .then(|| (end.tick - begin.tick, other, begin, end))
                })
        })
        .min_by_key(|(duration, _, _, _)| *duration);
    let deficit = |event: &reverserally_core::race::GateEvent| {
        reference.and_then(|(_, other, begin, end)| {
            let peer = other.events.iter().find(|e| {
                e.tick >= begin.tick
                    && e.tick <= end.tick
                    && e.gate == event.gate
                    && e.completed_laps == begin.completed_laps + u32::from(event.gate == gates)
            })?;
            Some((event.tick - start.tick) as i64 - (peer.tick - begin.tick) as i64)
        })
    };
    let delta = deficit(event);
    let previous = events
        .iter()
        .rev()
        .nth(1)
        .filter(|e| e.gate != gates && e.completed_laps == lap)
        .and_then(deficit);
    Some(Split {
        elapsed,
        delta,
        change: delta.zip(previous).map(|(now, before)| now - before),
    })
}

pub(super) fn label(split: Option<&Split>) -> (String, [u8; 3]) {
    match split {
        Some(Split {
            delta: Some(delta),
            change,
            ..
        }) => (
            format!(
                "{}{:.2}",
                if *delta < 0 { "-" } else { "+" },
                delta.unsigned_abs() as f64 / 100.
            ),
            if *delta < 0 {
                PURPLE
            } else {
                match change {
                    Some(change) if *change < 0 => GREEN,
                    Some(change) if *change > 0 => RED,
                    _ => WHITE,
                }
            },
        ),
        Some(split) => (time(split.elapsed), WHITE),
        None => ("--.--".into(), WHITE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(racer: &mut reverserally_core::race::Race, delta: i64) {
        let gates = racer.gate_count();
        racer.events.clear();
        racer.events.push(reverserally_core::race::GateEvent {
            tick: 100,
            gate: gates,
            completed_laps: 1,
            crossing_fraction: 0.5,
        });
        for gate in 1..=gates {
            racer.events.push(reverserally_core::race::GateEvent {
                tick: 100 + 1000 * gate as u64 / gates as u64,
                gate,
                completed_laps: 1 + u32::from(gate == gates),
                crossing_fraction: 0.5,
            });
        }
        racer.events.push(reverserally_core::race::GateEvent {
            tick: (1100 + 1000 * gates.div_ceil(2) as u64 / gates as u64)
                .checked_add_signed(delta)
                .unwrap(),
            gate: gates.div_ceil(2),
            completed_laps: 2,
            crossing_fraction: 0.5,
        });
        racer.lap_ticks = vec![100, 1000].into();
    }

    fn solo_split(racer: &reverserally_core::race::Race, tick: u64) -> Option<Split> {
        split(std::slice::from_ref(racer), 0, tick)
    }

    #[test]
    fn splits_use_earlier_best_full_lap_and_rebuild_on_seek_and_restore() {
        let mut race = super::super::tests::race(50);
        let racer = &mut race.racers[0];
        stage(racer, -25);
        let before = serde_json::to_value(&*racer).unwrap();
        assert_eq!(
            label(solo_split(racer, 99).as_ref()),
            ("--.--".into(), WHITE)
        );
        assert_eq!(
            label(solo_split(racer, 100).as_ref()),
            ("--.--".into(), WHITE)
        );
        assert_eq!(
            label(solo_split(racer, 600).as_ref()),
            ("5.00".into(), WHITE)
        );
        assert_eq!(
            label(solo_split(racer, 1100).as_ref()),
            ("10.00".into(), WHITE)
        );
        assert_eq!(
            label(solo_split(racer, 1575).as_ref()),
            ("-0.25".into(), PURPLE)
        );
        // A faster lap finishing later must not replace the reference retroactively.
        racer.events.push(reverserally_core::race::GateEvent {
            tick: 2000,
            gate: 2,
            completed_laps: 3,
            crossing_fraction: 0.5,
        });
        racer.lap_ticks.push(900);
        assert_eq!(
            label(solo_split(racer, 2000).as_ref()),
            ("-1.00".into(), PURPLE)
        );
        assert_eq!(
            label(solo_split(racer, 1575).as_ref()),
            ("-0.25".into(), PURPLE)
        );
        let restored: reverserally_core::race::Race =
            serde_json::from_value(before.clone()).unwrap();
        assert_eq!(
            label(solo_split(&restored, 1575).as_ref()),
            ("-0.25".into(), PURPLE)
        );
        assert_eq!(serde_json::to_value(&restored).unwrap(), before);
        racer.truncate_observations(600);
        assert_eq!(
            label(solo_split(racer, 600).as_ref()),
            ("5.00".into(), WHITE)
        );
        racer.reset();
        assert!(solo_split(racer, 600).is_none());
    }

    #[test]
    fn session_reference_uses_full_laps_and_orders_same_tick_finishes_by_fraction() {
        let mut race = super::super::tests::race(50);
        stage(&mut race.racers[0], -25);
        // A different release time must not become part of the lap's split.
        race.racers[1].events = [(400, 2, 1), (600, 1, 1), (1100, 2, 2)]
            .into_iter()
            .map(
                |(tick, gate, completed_laps)| reverserally_core::race::GateEvent {
                    tick,
                    gate,
                    completed_laps,
                    crossing_fraction: 0.25,
                },
            )
            .collect();
        assert_eq!(
            label(split(&race.racers, 0, 1575).as_ref()),
            ("+2.75".into(), WHITE)
        );
        race.racers[1].events[2].crossing_fraction = 0.75;
        assert_eq!(
            label(split(&race.racers, 0, 1575).as_ref()),
            ("-0.25".into(), PURPLE)
        );
        // A quick run-up alone cannot supply a reference.
        race.racers[1].events.truncate(1);
        assert_eq!(
            label(split(&race.racers, 0, 1575).as_ref()),
            ("-0.25".into(), PURPLE)
        );
    }
}
