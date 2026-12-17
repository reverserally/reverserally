//! Presentation of native wave timing; it never advances or pauses the race.
use crate::simulation::Simulation;

fn wave(sim: &Simulation, slot: usize) -> usize {
    sim.log
        .launch
        .metadata
        .roster
        .get(slot)
        .map_or(slot, |driver| driver.grid_slot_or(slot))
        / if sim.race.as_ref().is_some_and(|r| r.individual_starts()) {
            1
        } else {
            6
        }
        + 1
}

fn qualifying_shows_wave(sim: &Simulation, wave_number: usize) -> bool {
    !sim.race
        .as_ref()
        .is_some_and(|race| race.staggered_qualifying)
        || wave_number == 1
        || (0..sim.current.count).any(|slot| !sim.bridge.ai[slot] && wave(sim, slot) == wave_number)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lights {
    pub key: u64,
    pub wave: usize,
    pub lit: u32,
    pub go: bool,
}

pub fn lights(sim: &Simulation) -> Option<Lights> {
    if sim.race.as_ref().is_some_and(|r| r.individual_starts()) {
        if let Some(countdown) = sim
            .current
            .wave_countdown
            .filter(|countdown| qualifying_shows_wave(sim, countdown.wave))
        {
            let interval = sim.rally_interval_ticks();
            let duration = interval.min(210);
            let start = countdown.started_at_tick + interval - duration;
            if sim.current.source_tick >= start {
                return Some(Lights {
                    key: start,
                    wave: countdown.wave,
                    lit: 1 + ((sim.current.source_tick - start) * 3 / duration).min(2) as u32,
                    go: false,
                });
            }
        }
        return release(sim);
    }
    if let Some(countdown) = sim.current.wave_countdown {
        let time = sim
            .log
            .launch
            .metadata
            .launch_options
            .extended_grid_wave_time;
        return Some(Lights {
            key: countdown.started_at_tick,
            wave: countdown.wave,
            lit: 1
                + (sim
                    .current
                    .source_tick
                    .saturating_sub(countdown.started_at_tick)
                    * 3
                    / time.ticks())
                .min(2) as u32,
            go: false,
        });
    }
    release(sim)
}

pub fn visible_lights(sim: &Simulation) -> Option<Lights> {
    if let Some(race) = sim.race.as_ref().filter(|race| race.individual_starts()) {
        if race.staggered_qualifying {
            return lights(sim);
        }
        let human_driving = (0..sim.current.count).any(|slot| {
            !sim.bridge.ai[slot]
                && sim.current.released_at[slot].is_some()
                && !race.racers[slot].ended()
        });
        if human_driving {
            // With 1–2 second gaps the next driver's red lights start on this
            // release tick. Preserve the human's GO instead of hiding it.
            return release(sim).filter(|lights| {
                (0..sim.current.count).any(|slot| {
                    !sim.bridge.ai[slot] && sim.current.released_at[slot] == Some(lights.key)
                })
            });
        }
        return lights(sim);
    }
    let first_human_release = (0..sim.current.count)
        .filter(|&slot| !sim.bridge.ai[slot])
        .filter_map(|slot| sim.current.released_at[slot])
        .min();
    lights(sim).filter(|lights| {
        // Keep the first human's own GO when there is no next countdown,
        // but leave the track clear of subsequent waves once a human drives.
        first_human_release.is_none_or(|tick| lights.go && lights.key <= tick)
    })
}

// The GO sound can coincide with the next countdown's first red light.
pub fn release(sim: &Simulation) -> Option<Lights> {
    (0..sim.current.count)
        .filter_map(|i| sim.current.released_at[i].map(|tick| (tick, wave(sim, i))))
        .filter(|&(tick, _)| {
            tick > 0
                && sim
                    .current
                    .source_tick
                    .checked_sub(tick)
                    .is_some_and(|age| age < 70)
        })
        .max()
        .filter(|&(_, wave)| qualifying_shows_wave(sim, wave))
        .map(|(tick, wave)| Lights {
            key: tick,
            wave,
            lit: 0,
            go: true,
        })
}
