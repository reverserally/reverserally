//! Android race UI controls, view controls and spike flow.
pub use reverserally_core::android::*;
pub mod touch;
pub mod view_controls;

use crate::race_ui::{Action, Flow, Phase};
use anyhow::{Result, ensure};
use bevy::prelude::*;
use reverserally_core::{render_shared, simulation::Simulation};

/// Presentation commands only. The normal frame driver alone advances the session.
pub fn control_race_flow(sim: &mut Simulation, flow: &mut Flow, focused: bool) -> Result<bool> {
    if !sim.is_android_spike() || sim.failed {
        return Ok(false);
    }
    ensure!(
        sim.playback.is_none(),
        "Android race spike cannot use replay playback"
    );
    ensure!(
        sim.bridge.world().is_ok(),
        "Android race spike needs a native session"
    );
    let restart = sim.race.as_ref().is_some_and(|race| race.complete());
    if restart {
        sim.reset()?;
        flow.reset();
    }
    // Keep the completed race alive until the next presentation boundary resets it.
    sim.wait_for_race_confirmation = true;
    flow.action = if focused {
        match flow.phase {
            Phase::Briefing => Some(Action::Start),
            Phase::Paused => Some(Action::Resume),
            _ => None,
        }
    } else {
        None
    };
    Ok(restart)
}

#[derive(Component)]
struct Caption;

pub fn update_race_flow(world: &mut World) {
    if !world.non_send::<Simulation>().is_android_spike() {
        return;
    }
    let focused = world
        .query::<&Window>()
        .iter(world)
        .next()
        .is_some_and(|w| w.focused);
    let result = world.resource_scope(|world, mut flow: Mut<Flow>| {
        control_race_flow(&mut world.non_send_mut::<Simulation>(), &mut flow, focused)
    });
    match result {
        Ok(true) => {
            (reverserally_core::hooks::RenderHooks::get(world).reset_loading_clock)(world);
            if let Some(mut touch) = world.get_resource_mut::<touch::Controls>() {
                touch.clear();
            }
        }
        Ok(false) => {}
        Err(error) => {
            eprintln!("Android race spike failed: {error:#}");
            {
                let mut sim = world.non_send_mut::<Simulation>();
                if let Err(error) = sim.finish("failed", Some(format!("{error:#}"))) {
                    eprintln!(
                        "Cannot finish the failed run in {}: {error:#}",
                        sim.log.path.display()
                    );
                }
            }
            world.write_message(bevy::app::AppExit::error());
        }
    }
    world
        .resource_mut::<render_shared::ViewState>()
        .replay_controls_hidden = true;
    if world
        .query_filtered::<Entity, With<Caption>>()
        .iter(world)
        .next()
        .is_none()
    {
        world.spawn((
            Caption,
            Text::new("RACE · Player + 23 AI"),
            TextFont {
                font_size: bevy::text::FontSize::Px(18.),
                ..default()
            },
            Node {
                position_type: PositionType::Absolute,
                left: px(16),
                top: px(16),
                padding: UiRect::all(px(8)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.025, 0.035, 0.045, 0.9)),
            GlobalZIndex(100),
        ));
    }
}
