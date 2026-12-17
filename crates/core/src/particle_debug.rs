//! Debug HUD visibility and saved presentation settings. No native session mutations.
use bevy::prelude::*;
use reverserally_engine::settings::FpsDisplay;
pub use reverserally_engine::settings::SmokeDustStyle;
use serde::Serialize;

pub const MAX_WAKE_SECONDS: f32 = 8.;

pub use reverserally_engine::settings::EffectTuning as Tuning;

#[derive(Resource, Serialize)]
pub struct DebugControls {
    pub smoke_dust_style: SmokeDustStyle,
    pub particle_size: u16,
    pub enabled: bool,
    pub open: bool,
    pub corner: reverserally_engine::settings::HudCorner,
    pub scale: u16,
    pub fps: FpsDisplay,
    pub dust: Tuning,
    pub smoke: Tuning,
    pub water: Tuning,
    #[serde(skip)]
    pub drawn: usize,
    #[serde(skip)]
    pub limited: bool,
    #[serde(skip)]
    pub trail_segments: usize,
    #[serde(skip)]
    pub trail_coverage: f32,
    #[serde(skip)]
    pub trail_limited: bool,
}
impl Default for DebugControls {
    fn default() -> Self {
        Self {
            smoke_dust_style: SmokeDustStyle::Modern,
            particle_size: 100,
            enabled: false,
            open: false,
            corner: reverserally_engine::settings::HudCorner::TopLeft,
            scale: 50,
            fps: FpsDisplay::Off,
            dust: Tuning::default(),
            smoke: Tuning::smoke_default(),
            water: Tuning::default(),
            drawn: 0,
            limited: false,
            trail_segments: 0,
            trail_coverage: 0.,
            trail_limited: false,
        }
    }
}
impl DebugControls {
    pub fn tuning(&self, kind: u8) -> Tuning {
        let mut tuning = if matches!(kind, 0 | 3) {
            self.smoke
        } else if kind == 1 {
            self.water
        } else {
            self.dust
        };
        if self.smoke_dust_style == SmokeDustStyle::Classic {
            tuning.stream = false;
        }
        tuning
    }

    /// Edge-triggered HUD control deliberately avoids OS repeat while driving.
    pub fn input(&mut self, keys: &ButtonInput<KeyCode>, focused: bool) -> bool {
        if self.enabled && focused && keys.just_pressed(KeyCode::F6) {
            self.open = !self.open;
            true
        } else {
            false
        }
    }
}

#[cfg(feature = "graphics")]
pub fn keyboard(
    flow: Res<crate::race_flow::Flow>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window>,
    options: Option<Res<crate::options_state::Editor>>,
    mut settings: ResMut<DebugControls>,
    mut sim: NonSendMut<crate::simulation::Simulation>,
) {
    // Keep non-send simulation access inside this main-thread system, not a
    // schedule condition that Bevy may evaluate on a worker thread.
    if (flow.phase != crate::race_flow::Phase::Racing && sim.playback.is_none())
        || options.as_ref().is_some_and(|e| e.open)
        || flow.save_dialog.is_some()
    {
        return;
    }
    let hotkeys = crate::input::shortcuts(options.as_deref());
    let resolved = hotkeys.physical(&keys);
    if settings.input(&resolved, window.focused) {
        // Finalized with the run log; not part of physics checkpoints.
        sim.log.manifest["cloud_debug"] = serde_json::to_value(&*settings).unwrap();
    }
}
