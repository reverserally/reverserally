//! Small configuration types and camera/thread hooks shared between physics,
//! assets, editor-core and higher engine layers without upward dependencies.
use anyhow::{Result, ensure};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ForceObjectStyle {
    #[default]
    Off,
    Gr1,
    Gr2,
}

impl ForceObjectStyle {
    pub fn use_gr1(self, authored: bool) -> bool {
        match self {
            Self::Off => authored,
            Self::Gr1 => true,
            Self::Gr2 => false,
        }
    }
}

/// Stage starts use their own interval, independent of extended circuit grids.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RallySettings {
    pub enabled: bool,
    pub start_interval: f64,
}

impl Default for RallySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            start_interval: 3.,
        }
    }
}

impl RallySettings {
    pub fn validate(self) -> Result<()> {
        ensure!(
            self.start_interval.is_finite()
                && (1. ..=20.).contains(&self.start_interval)
                && self.start_interval.fract() == 0.,
            "Rally start interval must be 1..20 whole seconds"
        );
        Ok(())
    }

    pub fn interval_ticks(self) -> u64 {
        self.start_interval as u64 * 100
    }
}

/// Optional platform hook called on background forecast worker threads (Android ADPF).
static FRAME_THREAD_HOOK: OnceLock<fn()> = OnceLock::new();

pub fn set_frame_thread_hook(hook: fn()) {
    let _ = FRAME_THREAD_HOOK.set(hook);
}

pub fn register_frame_thread() {
    if let Some(hook) = FRAME_THREAD_HOOK.get() {
        hook();
    }
}

/// GR2's camera-up displacement in world units; GR1 uses the neutral value 100.
pub fn track_camera_height_offset(height: u8) -> f32 {
    (f32::from(height) - 100.) * 0.5
}

/// The two formats author their cameras against different reference frames.
#[derive(Clone, Copy, Debug, Serialize)]
pub enum TrackCameraFraming {
    Gr1 { corner_heights: [f32; 4] },
    Gr2 { center_height: f32 },
}

/// Authored camera inputs. See FORMATS.md for the per-format camera contract.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct TrackCamera {
    pub angle: f32,
    pub rotation: f32,
    pub zoom: f32,
    pub height: u8,
    pub size: f32,
    pub framing: TrackCameraFraming,
}

impl TrackCamera {
    /// Build from admitted visual fields, with the format's terrain reference.
    pub fn new(size: f32, angle: i16, rotation: i16, zoom: u8, height: u8, heights: &[u8]) -> Self {
        use crate::terrain_data::{height_sample, height_scale, height_side};
        let side = height_side(heights);
        Self {
            size,
            angle: f32::from(angle),
            rotation: f32::from(rotation),
            zoom: f32::from(zoom) * 0.01,
            height,
            framing: if side == 256 {
                TrackCameraFraming::Gr2 {
                    center_height: height_sample(heights, (side / 2) * (side + 1))
                        * height_scale(heights),
                }
            } else {
                TrackCameraFraming::Gr1 {
                    corner_heights: [0, side - 1, side * (side - 1), side * side - 1]
                        .map(|i| height_sample(heights, i) * height_scale(heights)),
                }
            },
        }
    }
}
