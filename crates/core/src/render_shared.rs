//! Presentation markers, view state and car visibility math shared across core, race-ui, render and audio.
use crate::{bridge::State, graphics::FrameTimes, input::PlayersInput, simulation::Simulation};
use bevy::prelude::*;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Component)]
pub struct Car(pub usize);

#[derive(Component)]
pub struct FollowCamera;

#[derive(Component)]
pub struct Hud;

/// The session shows and sounds missed checkpoints.
#[derive(Resource, Default)]
pub struct CheckpointVisualEnabled(pub bool);

impl CheckpointVisualEnabled {
    /// Live sessions follow their captured rule; playback also follows the
    /// viewer's preference, since replays recorded before the rule existed
    /// carry none.
    pub fn new(
        sim: &Simulation,
        preference: reverserally_engine::settings::MissedCheckpoints,
    ) -> Self {
        Self(
            sim.log
                .launch
                .metadata
                .launch_options
                .missed_checkpoints
                .feedback()
                || (sim.playback.is_some() && preference.feedback()),
        )
    }
}

#[derive(Resource)]
pub struct ViewState {
    pub paused: bool,
    pub debug_controls: bool,
    pub debug_paused: bool,
    pub debug_control_was_paused: bool,
    pub follow_player: usize,
    pub input: PlayersInput,
    pub last_frame: Instant,
    pub frame_period: Duration,
    /// Screenshots not yet taken, as (tick, file), earliest first.
    pub screenshots: Vec<(u64, PathBuf)>,
    /// Screenshot files requested from the renderer.
    pub screenshots_saving: Vec<PathBuf>,
    pub frames: u64,
    pub frame_ms: f64,
    pub frame_times: FrameTimes,
    pub fps_history: crate::fps_panel::History,
    pub fps_target: u32,
    pub screenshot_started: Option<Instant>,
    pub hud_hidden: bool,
    pub car_names_hidden: bool,
    pub replay_controls_hidden: bool,
    pub suspended_clouds: Option<crate::particle_render::CloudHistory>,
    pub resume_lights_started: bool,
    pub rewind_clouds: Option<crate::particle_render::CloudHistory>,
    pub rewind_key_origin: Option<crate::race_flow::Phase>,
    pub rewind_enabled: bool,
    pub pause_on_focus_loss: bool,
}

impl ViewState {
    /// The run saves screenshots.
    pub fn captures(&self) -> bool {
        !self.screenshots.is_empty() || !self.screenshots_saving.is_empty()
    }

    /// The tick of the next screenshot to take.
    pub fn next_screenshot_tick(&self) -> Option<u64> {
        self.screenshots.first().map(|&(tick, _)| tick)
    }

    /// Take the screenshots due by `tick`, or every remaining one at the
    /// end, returning their files.
    pub fn take_due_screenshots(&mut self, tick: u64, end: bool) -> Vec<PathBuf> {
        let due = if end {
            self.screenshots.len()
        } else {
            self.screenshots.partition_point(|&(at, _)| at <= tick)
        };
        let files: Vec<_> = self.screenshots.drain(..due).map(|(_, f)| f).collect();
        if !files.is_empty() {
            self.screenshots_saving.extend(files.iter().cloned());
            self.screenshot_started = Some(Instant::now());
        }
        files
    }

    /// Every screenshot has been taken and is on disk.
    pub fn screenshots_saved(&self) -> bool {
        self.screenshots.is_empty() && self.screenshots_saving.iter().all(|f| f.exists())
    }

    pub fn sound_paused(&self) -> bool {
        self.paused
    }
    /// Whether the session runs as if the window had focus. With Pause on
    /// focus loss off, losing focus only stops input, which stays gated on
    /// `Window::focused` itself.
    pub fn attended(&self, window: &Window) -> bool {
        window.focused || !self.pause_on_focus_loss
    }
    /// Android always pauses: a background app has no surface to draw to.
    pub fn set_pause_on_focus_loss(&mut self, args: &crate::Args) {
        self.pause_on_focus_loss = args.preferences.window.pause_on_focus_loss || args.is_android();
    }
    pub fn render_alpha(&self, sim: &Simulation) -> f32 {
        if let Some(network) = &sim.network
            && !network.is_host()
        {
            return network.alpha;
        }
        // A completed script may wait several frames for screenshot readback.
        // Freeze its final pose/time rather than cycling the last tick's alpha.
        if self.paused || sim.finished || sim.remaining() == 0 || sim.bridge.tick == 0 {
            1.0
        } else {
            sim.clock.alpha() as f32
        }
    }
}

pub fn active(world: &World) -> bool {
    world.contains_non_send::<Simulation>()
}

pub fn pose(state: &State) -> Transform {
    reverserally_visual::visual_mesh::car_pose(state)
}

pub fn interpolated_pose(before: &State, after: &State, alpha: f32) -> Transform {
    let before = pose(before);
    let after = pose(after);
    Transform::from_translation(before.translation.lerp(after.translation, alpha))
        .with_rotation(before.rotation.slerp(after.rotation, alpha))
}

pub fn displayed_pose(sim: &Simulation, slot: usize, alpha: f32) -> Transform {
    let pose = interpolated_pose(&sim.previous.cars[slot], &sim.current.cars[slot], alpha);
    sim.network
        .as_ref()
        .map_or(pose, |n| n.visual_pose(slot, pose))
}

pub fn proximity_fade(distance: f32, outer: f32) -> f32 {
    ((distance - 1.5) / (outer - 1.5)).clamp(0., 1.)
}

/// A blended car writes depth, at any opacity, so its own hidden faces (the
/// far side, floor, far wheels and head of a double-sided HD body) cannot
/// paint over the faces in front of them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CarPaint {
    Opaque,
    Blended,
}

/// `passing` includes the blue flag fade; the blue dot leaves it out so it
/// still marks a lapped car that has faded from sight.
pub fn car_appearance(
    sim: &Simulation,
    slot: usize,
    nearest_human: f32,
    passing: bool,
) -> (f32, CarPaint) {
    if sim.prequalified(slot) || sim.left_track(slot) {
        return (0., CarPaint::Opaque);
    }
    if sim.race.as_ref().is_some_and(|r| r.individual_starts()) {
        if sim.current.released_at[slot].is_none() {
            if sim.current.source_tick == 0 {
                return (0., CarPaint::Opaque);
            }
            let roster = &sim.log.launch.metadata.roster;
            let rank = |i: usize| roster.get(i).map_or(i, |driver| driver.grid_slot_or(i));
            let next = (0..sim.current.count)
                .filter(|&i| sim.current.released_at[i].is_none())
                .min_by_key(|&i| rank(i));
            return (
                if next == Some(slot) && sim.rally_start_clear(slot) {
                    1.
                } else {
                    0.
                },
                CarPaint::Opaque,
            );
        }
        return (1., CarPaint::Opaque);
    }
    if sim.current.source_tick == 0
        && sim.current.released_at[slot].is_some()
        && sim
            .log
            .launch
            .metadata
            .launch_options
            .extended_starting_grid
        && !sim.log.launch.metadata.launch_options.hotlap
    {
        return (1., CarPaint::Opaque);
    }
    if sim.current.consumables[slot].waiting && sim.current.released_at[slot].is_none() {
        // The first wave occupies the grid throughout the ordinary countdown.
        // Later waves appear only once that countdown has released it.
        if sim.current.source_tick == 0 {
            return (0., CarPaint::Opaque);
        }
        let roster = &sim.log.launch.metadata.roster;
        let rank = |i: usize| roster.get(i).map_or(i, |driver| driver.grid_slot_or(i));
        let wave_size = sim.initial.released_at[..sim.current.count]
            .iter()
            .filter(|&&tick| tick == Some(0))
            .count()
            .max(1);
        let next = (0..sim.current.count)
            .filter(|&i| sim.current.released_at[i].is_none())
            .map(rank)
            .min();
        if next.is_none_or(|next| rank(slot) / wave_size != next / wave_size) {
            return (0., CarPaint::Opaque);
        }
        let nearest = (0..sim.current.count)
            .filter(|&i| i != slot && sim.current.released_at[i].is_some())
            .map(|i| {
                pose(&sim.current.cars[slot])
                    .translation
                    .distance(pose(&sim.current.cars[i]).translation)
            })
            .fold(f32::INFINITY, f32::min);
        return (proximity_fade(nearest, 6.5), CarPaint::Blended);
    }
    if sim.current.controller_ghosts[slot] {
        return (0.35, CarPaint::Blended);
    }
    let ai = ai_driven(sim, slot);
    let non_contact = sim.log.launch.metadata.launch_options.hotlap
        || sim.race.as_ref().is_some_and(|race| race.qualifying);
    let state = sim.current.consumables[slot];
    // The fade shows other humans a car is ghosted; AI drivers know without
    // it, so a lone human's released wave ghost stays solid.
    if state.ghost
        && !state.pit_ghost
        && (ai || another_human(sim, slot))
        && !non_contact
        && sim
            .log
            .launch
            .metadata
            .launch_options
            .extended_starting_grid
    {
        return (0.35, CarPaint::Blended);
    }
    if ai && non_contact {
        return (proximity_fade(nearest_human, 6.5), CarPaint::Blended);
    }
    if ai && state.ghost {
        let opacity = if state.pit_ghost {
            proximity_fade(nearest_human, 6.5)
        } else {
            0.35 * proximity_fade(nearest_human, 5.5)
        };
        (opacity, CarPaint::Blended)
    } else if state.pit_ghost {
        pit_ghost_appearance(sim, slot)
    } else if passing {
        passing_appearance(sim, slot, ai)
    } else {
        (1., CarPaint::Opaque)
    }
}

pub fn ai_driven(sim: &Simulation, slot: usize) -> bool {
    sim.bridge.ai[slot] || sim.current.controllers[slot] == 1
}

/// Whether a human other than this car's driver is still racing.
fn another_human(sim: &Simulation, slot: usize) -> bool {
    (0..sim.current.count)
        .any(|other| other != slot && !ai_driven(sim, other) && !sim.left_track(other))
}

/// The opacity of two cars of the same kind that blue flags let pass through
/// each other, once they overlap: both stay in sight.
const PASSING: f32 = 0.35;

/// Cars that blue flags let pass through each other fade as they meet. A
/// human car never fades for an AI car; the AI car fades from sight instead,
/// as AI cars do around humans in qualifying. Two human cars, or two AI cars,
/// both fade to [PASSING].
fn passing_appearance(sim: &Simulation, slot: usize, ai: bool) -> (f32, CarPaint) {
    let here = pose(&sim.current.cars[slot]).translation;
    let nearest = |human: bool| {
        (0..sim.current.count)
            .filter(|&other| {
                other != slot
                    && ai_driven(sim, other) != human
                    && sim.current.blue_flagged(slot, other)
            })
            .map(|other| here.distance(pose(&sim.current.cars[other]).translation))
            .fold(f32::INFINITY, f32::min)
    };
    let alike = PASSING + (1. - PASSING) * proximity_fade(nearest(!ai), 6.5);
    let for_human = if ai {
        proximity_fade(nearest(true), 6.5)
    } else {
        1.
    };
    let opacity = for_human.min(alike);
    if opacity < 1. {
        (opacity, CarPaint::Blended)
    } else {
        (1., CarPaint::Opaque)
    }
}

/// A human car in an extended-grid pit stop passes through the others. The
/// fade tells other human drivers, so it fades to [PASSING] only as another
/// human car meets it; AI drivers and a lone human see it solid.
fn pit_ghost_appearance(sim: &Simulation, slot: usize) -> (f32, CarPaint) {
    let here = pose(&sim.current.cars[slot]).translation;
    let nearest = (0..sim.current.count)
        .filter(|&other| other != slot && !ai_driven(sim, other) && !sim.left_track(other))
        .map(|other| here.distance(pose(&sim.current.cars[other]).translation))
        .fold(f32::INFINITY, f32::min);
    let opacity = PASSING + (1. - PASSING) * proximity_fade(nearest, 6.5);
    if opacity < 1. {
        (opacity, CarPaint::Blended)
    } else {
        (1., CarPaint::Opaque)
    }
}

pub fn car_opacity(sim: &Simulation, slot: usize, nearest_human: f32) -> f32 {
    car_appearance(sim, slot, nearest_human, true).0
}

/// Whether the car is drawn at all, leaving out the blue flag fade.
pub fn shown_before_passing(sim: &Simulation, slot: usize) -> bool {
    car_appearance(sim, slot, f32::INFINITY, false).0 > 0.
}

/// Pure helper shared by HUD and audio to detect low-fuel warnings.
pub fn session_fuel_warnings(sim: &Simulation) -> Vec<bool> {
    crate::fuel::fuel_warnings(
        sim.race.as_ref(),
        &sim.current,
        sim.log.launch.metadata.settings.fuel_use,
        sim.log.launch.track.lap_length_meters,
    )
}
