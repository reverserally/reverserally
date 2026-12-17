//! Auto wave time. A throwaway copy of the race drives off its grid, every
//! car as AI without driving errors, and releases each later wave as soon as
//! every car before it is clear of the grid slots. The longest of those gaps
//! becomes the race's one wave time: every wave waits the same, and a car
//! that is slow or stuck in the race itself holds no wave back.
use super::{
    start_grid::{StartGrid, WaveTime},
    takeover,
    world::World,
};
use anyhow::Result;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measured {
    pub time: WaveTime,
    /// Ticks the copy drove, until the last wave's release.
    pub ticks: u64,
}

/// Measure `world`'s wave time, or `None` where no wave waits: rally stages,
/// rolling and flying starts, a grid that holds the whole field, a zero wave
/// time, or a course without an AI route to drive on. `world` must be fully
/// configured and unstarted; it stays unchanged.
pub fn measure(world: &World) -> Result<Option<Measured>> {
    let Some(grid) = &world.start_grid else {
        return Ok(None);
    };
    if world.tick != 0
        || grid.rally
        || grid.rolling.is_some()
        || grid.countdown.is_none()
        || !takeover::has_racing_line(world)
    {
        return Ok(None);
    }
    let count = world.cars.len();
    let mut sim = world.clone();
    // Humans leave the grid as AI do. Their own start never moves a wave.
    let modes: Vec<_> = sim
        .skills
        .iter()
        .map(|skill| {
            if skill.is_none() {
                takeover::AI
            } else {
                takeover::HUMAN
            }
        })
        .collect();
    let mut drivers = sim.takeover.clone();
    drivers.apply(&modes, 0)?;
    for slot in (0..count).filter(|&slot| sim.skills[slot].is_none()) {
        drivers.begin(slot, &sim);
    }
    sim.takeover = drivers;
    // Consistency 10 never schedules a driving error, so a chance spin
    // cannot set the time.
    super::gr2_ai::consistency::configure(&mut sim, &vec![10; count], 0)?;
    // The cap releases a wave whose cars never clear the grid.
    StartGrid::configure(&mut sim, WaveTime::MAX)?;
    let keys = vec![[false; 4]; count];
    // A car that has driven off the slots stays past them, though a bend
    // may later carry it behind them.
    let mut past = vec![false; count];
    let mut longest = 0;
    while sim
        .start_grid
        .as_ref()
        .is_some_and(|grid| grid.countdown.is_some())
    {
        let released = sim.start_grid.as_ref().unwrap().released;
        super::step::advance(&mut sim, &keys)?;
        let pit_ghost = sim.pit_traffic.as_ref().map(|p| p.ghost.as_slice());
        let grid = sim.start_grid.as_mut().unwrap();
        if grid.released != released {
            return Ok(Some(Measured {
                time: WaveTime::MAX,
                ticks: sim.tick,
            }));
        }
        for &j in grid.released_cars() {
            past[j] |= grid.past_next_wave(j, &sim.cars);
        }
        // Cars in the pit lane are ghosts that cannot meet a starter.
        if grid
            .released_cars()
            .iter()
            .all(|&j| past[j] || pit_ghost.is_some_and(|p| p[j]))
        {
            longest = longest.max(sim.tick - grid.wave_tick);
            grid.release_next(sim.tick, &sim.cars, pit_ghost);
        }
    }
    Ok(Some(Measured {
        time: WaveTime::covering(longest),
        ticks: sim.tick,
    }))
}
