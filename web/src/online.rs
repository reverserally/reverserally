//! Browser rooms replay the exact controls accepted by the host, in fixed-tick order.
use super::{Game, Run};
use anyhow::{Result, ensure};
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Role {
    Solo,
    Host,
    Guest(usize),
}
impl Role {
    pub(super) fn admit(value: u8, run: &Run, verify: bool) -> Result<Self> {
        let network = run.session.metadata.launch_options.network_controllers;
        match (value, network, verify) {
            (0, false, _) => Ok(Self::Solo),
            (1, true, false) => Ok(Self::Host),
            (2..=4, true, false)
                if run.session.world.skills.get(usize::from(value - 1)) == Some(&None) =>
            {
                Ok(Self::Guest(usize::from(value - 1)))
            }
            _ => anyhow::bail!("Invalid role for this race"),
        }
    }
    pub(super) fn active(self) -> bool {
        self != Self::Solo
    }
    pub(super) fn slot(self) -> usize {
        match self {
            Self::Guest(slot) => slot,
            _ => 0,
        }
    }
}
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = roomState)]
    fn state(tick: u32) -> u8;
    #[wasm_bindgen(js_name = roomControls)]
    fn controls(tick: u32) -> u32;
    #[wasm_bindgen(js_name = roomPublish)]
    fn publish(first: u32, commands: &[u32]);
    #[wasm_bindgen(js_name = roomDrain)]
    fn drain() -> Vec<u32>;
    #[wasm_bindgen(js_name = roomFinish)]
    fn finish(tick: u32, early: bool, digest: &str);
    #[wasm_bindgen(js_name = roomFailure)]
    pub(super) fn fail(reason: &str);
}

// Low bits describe release, local pause, an authoritative early finish and disconnection.
pub(super) fn drive(game: &mut Game, elapsed: f64) -> Result<bool> {
    let tick = u32::try_from(game.run.session.tick)?;
    let flags = state(tick);
    if flags & 8 != 0 {
        game.paused = true;
        return Ok(false);
    }
    if flags & 1 == 0 {
        return Ok(false);
    }
    game.paused = flags & 2 != 0;
    let early = flags & 4 != 0;
    if early && !game.run.race.complete() {
        game.run.race.end_session()?;
    }
    if game.run.race.complete() {
        return Ok(early);
    }
    if game.countdown > 0. {
        game.countdown = (game.countdown - elapsed).max(0.);
        return Ok(false);
    }
    if matches!(game.room, Role::Guest(_)) {
        let commands = drain();
        ensure!(commands.len() <= 8, "Too many room ticks in one update");
        for bits in commands {
            ensure!(
                bits <= 0xffffff && !game.run.race.complete(),
                "Invalid confirmed race tick"
            );
            game.run.room_tick(bits)?;
        }
    } else {
        game.accumulator += elapsed;
        let ticks = ((game.accumulator / 0.01).floor() as usize).min(8);
        let mut batch = [0u32; 8];
        let mut count = 0;
        for entry in &mut batch[..ticks] {
            *entry = controls(game.run.session.tick as u32);
            game.run.room_tick(*entry)?;
            game.accumulator -= 0.01;
            count += 1;
            if game.run.race.complete() {
                break;
            }
        }
        if count > 0 {
            publish(tick + 1, &batch[..count]);
        }
        if game.accumulator >= 0.01 {
            let remainder = game.accumulator % 0.01;
            game.discarded += game.accumulator - remainder;
            game.accumulator = remainder;
        }
    }
    Ok(false)
}
pub(super) fn confirm(game: &mut Game, early: bool) -> Result<bool> {
    let tick = u32::try_from(game.run.session.tick)?;
    if game.finish_digest.is_none() {
        let digest = game.run.state_digest()?;
        finish(tick, early, &digest);
        game.finish_digest = Some(digest);
    }
    Ok(state(tick) & 16 != 0)
}

/// Replay a captured race on the browser target without constructing a Bevy app.
#[wasm_bindgen]
pub fn verify_room(grid: &[u8], commands: &[u32], early: bool) -> Result<String, JsValue> {
    let replay = || -> Result<String> {
        let package: super::Package = super::Package::decode(grid)?;
        let mut run = package.run()?;
        Role::admit(1, &run, false)?;
        for &command in commands {
            ensure!(
                command <= 0xffffff && !run.race.complete(),
                "Invalid captured race tick"
            );
            run.room_tick(command)?;
        }
        if early {
            run.race.end_session()?;
        }
        ensure!(run.race.complete(), "Captured race did not finish");
        let metadata = &package.launch.metadata;
        let setup = serde_json::json!({
            "track": package.launch.track.name,
            "kilometers": metadata.launch_options.kilometers,
            "reverse": metadata.launch_options.reverse_track,
            "cars": metadata.roster.iter().map(|r| &r.car_name).collect::<Vec<_>>(),
            "fuel": metadata.settings.fuel_use, "tyres": metadata.settings.tyre_wear,
            "damage": metadata.settings.damage, "time": metadata.lighting.start_time,
            "weather": metadata.weather.scenario, "slipstream": metadata.launch_options.slipstream,
            "winner": package.awards.positions[0], "fastest": package.awards.fastest_lap,
        });
        Ok(serde_json::json!({"setup":setup, "digest":run.state_digest()?}).to_string())
    };
    replay().map_err(|error| JsValue::from_str(&format!("{error:#}")))
}
