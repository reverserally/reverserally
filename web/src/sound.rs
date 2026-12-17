use super::{
    Game,
    observation::{Surface, effect_gain, engine_pitch, skid_energy},
};
use bevy::prelude::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = presentRaceAudio)]
    fn mix(
        pitches: &[f32],
        human_skid: f32,
        ai_skid: f32,
        impact: f32,
        rain: f32,
        countdown: i32,
        final_lap: bool,
        winner: bool,
        low_fuel: bool,
        clock: i32,
        paused: bool,
        finished: bool,
    );
}

pub(super) fn present(game: Res<Game>, mut last: Local<(u64, f32)>) {
    let run = &game.run;
    let world = &run.session.world;
    let mut pitches = [0.; reverserally_game::session::observation::MAX_PLAYERS];
    let mut skid = [0.; 2];
    for (slot, car) in world.cars.iter().enumerate() {
        let previous = &run.previous.cars[slot].values;
        pitches[slot] = engine_pitch(
            previous[18] as f32,
            car.param(0xa8),
            (previous[1] as f32) < world.water,
        );
        skid[usize::from(slot != game.room.slot())] += skid_energy(
            car,
            previous,
            world.cars.len(),
            world.drawing.cell,
            Surface::Paged(&world.material),
        );
    }
    let delta = if run.session.tick > last.0 {
        world.impact - last.1
    } else {
        0.
    };
    *last = (run.session.tick, world.impact);
    let winner = !run.race.finish_order.is_empty();
    let racer = &run.race.racers[game.room.slot()];
    let per_lap =
        u64::from(world.settings.fuel_use) * u64::from(game.package.launch.track.lap_length_meters);
    let low_fuel = !winner
        && !racer.ended()
        && racer
            .target_laps
            .saturating_sub(racer.lap_ticks.len() as u32)
            > 1
        && u64::from(racer.fuel_sample.available) < per_lap * 21 / 10;
    pitches.swap(0, game.room.slot());
    mix(
        &pitches[..world.cars.len()],
        skid[0],
        skid[1],
        if delta > 1. { effect_gain(delta) } else { 0. },
        run.frame.weather.rain,
        (game.countdown / 0.7).ceil() as i32,
        !winner && run.race.target_laps > 1 && run.race.leader_laps() + 1 >= run.race.target_laps,
        winner,
        low_fuel,
        // A timed session's clock as shown, in whole seconds; -1 untimed.
        run.race
            .time_remaining()
            .map_or(-1, |ticks| ticks.div_ceil(100) as i32),
        game.paused || game.error.is_some(),
        run.race.complete(),
    );
}
