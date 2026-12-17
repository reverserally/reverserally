//! Session-owned controller selection from the decoded track format.
use super::{ai, gr2_ai, records::Vehicle, world::World};
use crate::assets::track::Track;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum AiModule {
    #[default]
    Gr1,
    Gr2,
}

impl AiModule {
    pub fn for_track(track: &Track) -> Self {
        if track.gr2.is_some() {
            Self::Gr2
        } else {
            Self::Gr1
        }
    }
}

pub fn select(world: &mut World, track: &Track, module: AiModule) -> Result<()> {
    ensure!(
        world.tick == 0,
        "AI module must be selected before simulation starts"
    );
    world.gr2_ai = match module {
        AiModule::Gr2 if world.skills.iter().any(Option::is_some) => {
            Some(gr2_ai::Context::new(track, world)?)
        }
        _ => None,
    };
    Ok(())
}

pub fn select_session(
    world: &mut World,
    track: &Track,
    module: AiModule,
    race_laps: Option<u16>,
    network_controllers: bool,
) -> Result<()> {
    select(world, track, module)?;
    if network_controllers {
        world.laps = race_laps.unwrap_or(999);
        world.leader_lap = 0;
    }
    // A human-only race can still run on a track whose AI route is unfinished.
    if race_laps.is_some()
        && module == AiModule::Gr2
        && world.gr2_ai.is_none()
        && super::takeover::has_racing_line(world)
    {
        world.gr2_ai = gr2_ai::Context::new(track, world).ok();
    }
    Ok(())
}

pub fn decide(v: &mut Vehicle, slot: usize, world: &mut World) -> Result<(i32, f32)> {
    if world.gr2_ai.is_some() {
        gr2_ai::decide(v, slot, world)
    } else {
        let others = ai::nearby(&world.cars);
        ai::decide(v, &others[..world.cars.len()], slot, world)
    }
}
