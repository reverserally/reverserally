//! Optional presentation only. Classic preserves the original race colours.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u32)]
pub enum Grade {
    #[default]
    Classic,
    Cinematic,
    Vibrant,
    Warm,
    Vintage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualEffects {
    pub god_rays: bool,
    pub bloom: bool,
    pub sun_glare: bool,
    pub lens_flare: bool,
    pub light_streaks: bool,
    pub occlusion: bool,
    pub water_reflections: bool,
    pub wet_reflections: bool,
    pub car_reflections: bool,
    pub headlight_beams: bool,
    pub splashes: bool,
    pub ground_mist: bool,
    pub wind: bool,
    pub particles: bool,
    pub heat_haze: bool,
    pub lightning: bool,
    pub grade: Grade,
    pub vignette: bool,
    pub tilt_shift: bool,
    pub depth_of_field: bool,
    pub motion_blur: bool,
    pub sharpen: bool,
    pub film_grain: bool,
}
