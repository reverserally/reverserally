//! Presentation settings and bounded frame-time diagnostics; no simulation inputs.
use serde::Serialize;
#[cfg(feature = "graphics")]
use std::collections::VecDeque;

pub use reverserally_engine::settings::{
    Antialiasing, CarShading, Foliage, ShadowMode, Skybox, TerrainFilter, WheelOverride,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum, Serialize, serde::Deserialize)]
#[cfg_attr(feature = "graphics", derive(bevy::prelude::Resource))]
#[serde(rename_all = "lowercase")]
pub enum Atmosphere {
    Rays,
    Glow,
    Cinematic,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[cfg_attr(feature = "graphics", derive(bevy::prelude::Resource))]
pub struct Settings {
    pub looks: reverserally_engine::settings::VisualEffects,
    pub terrain_filter: TerrainFilter,
    pub terrain_reconstruction: bool,
    pub car_shading: CarShading,
    pub hd_cars: bool,
    pub default_wheel_style: WheelOverride,
    pub default_sd_head: bool,
    pub hd_car_textures: bool,
    pub real_spheres: bool,
    pub foliage: Foliage,
    pub trees: bool,
    pub bushes: bool,
    /// Prepare land, trees and water beyond the track square for new scenes.
    pub outside_world: bool,
    pub skybox: Skybox,
    /// Draw the wall around the track square. Contacts never depend on it.
    pub boundary_wall: bool,
    pub terrain_shading: &'static str,
    pub terrain_pipeline: &'static str,
    /// Scenery and terrain shadows.
    pub shadow_mode: ShadowMode,
    /// Race car shadows, independent of the scenery's.
    pub car_shadow_mode: ShadowMode,
    pub headlights: bool,
    pub brake_lights: bool,
    pub antialiasing: Antialiasing,
    pub msaa_samples: u32,
    pub shadow_map_size: usize,
    pub anisotropy: u16,
    /// Most lines along the race scene's shorter edge, or 0 for native.
    pub scene_resolution: u32,
    pub shadow_depth_bias: f32,
    pub shadow_normal_bias: f32,
}

impl Settings {
    /// Whether the sun renders a shadow map: scenery or cars ask for Full.
    pub fn shadow_maps(&self) -> bool {
        self.shadow_mode == ShadowMode::Full || self.car_shadow_mode == ShadowMode::Full
    }
    /// Set car shadows; `map_size` is the chosen resolution, used when either
    /// mode renders a shadow map.
    pub fn set_car_shadows(&mut self, mode: ShadowMode, map_size: u32) {
        self.car_shadow_mode = mode;
        self.shadow_map_size = if self.shadow_maps() {
            map_size as usize
        } else {
            1
        };
    }
    #[cfg(feature = "graphics")]
    pub fn fxaa(&self) -> bevy_anti_alias::fxaa::Fxaa {
        bevy_anti_alias::fxaa::Fxaa {
            enabled: self.antialiasing == Antialiasing::Fxaa,
            ..Default::default()
        }
    }
    #[cfg(feature = "graphics")]
    pub fn supports_msaa(&self, adapter: &bevy::render::renderer::RenderAdapter) -> bool {
        use bevy::render::render_resource::TextureFormat;
        [TextureFormat::Rgba8UnormSrgb, TextureFormat::Depth32Float]
            .into_iter()
            .all(|format| {
                adapter
                    .get_texture_format_features(format)
                    .flags
                    .sample_count_supported(self.msaa_samples)
            })
    }
    pub fn from_options(
        terrain_filter: TerrainFilter,
        terrain_reconstruction: bool,
        shadow_mode: ShadowMode,
        antialiasing: Antialiasing,
        shadow_map_size: u32,
        anisotropy: u16,
    ) -> Self {
        Self {
            terrain_filter,
            terrain_reconstruction,
            car_shading: CarShading::Classic,
            hd_cars: false,
            default_wheel_style: WheelOverride::Off,
            default_sd_head: false,
            hd_car_textures: true,
            real_spheres: false,
            foliage: Foliage::Classic,
            trees: true,
            bushes: true,
            outside_world: false,
            skybox: Skybox::Classic,
            boundary_wall: true,
            terrain_shading: "palette-tone-v3-soil-contrast",
            terrain_pipeline: match (terrain_filter, terrain_reconstruction) {
                (TerrainFilter::Smooth, false) => "surface-layer-v4-surface-skids",
                (TerrainFilter::Classic, false) => "surface-layer-classic-v4-display-palette",
                (TerrainFilter::Textured, false) => "surface-layer-textured-v2",
                (TerrainFilter::Smooth, true) => "anime-all-materials-v3-2048-smooth-interiors",
                (TerrainFilter::Classic, true) => {
                    "anime-all-materials-v4-2048-display-palette-interiors"
                }
                (TerrainFilter::Textured, true) => {
                    "anime-all-materials-v3-2048-textured-family-interiors"
                }
                (TerrainFilter::Nearest, false) => "source-pixels-nearest-v1",
                (TerrainFilter::Nearest, true) => {
                    "anime-all-materials-v4-2048-nearest-point-interiors"
                }
            },
            shadow_mode,
            car_shadow_mode: shadow_mode,
            headlights: true,
            brake_lights: true,
            antialiasing,
            msaa_samples: antialiasing.msaa_samples(),
            shadow_map_size: if shadow_mode == ShadowMode::Full {
                shadow_map_size as usize
            } else {
                1
            },
            anisotropy,
            looks: Default::default(),
            scene_resolution: 0,
            shadow_depth_bias: reverserally_engine::lighting::SHADOW_DEPTH_BIAS,
            shadow_normal_bias: reverserally_engine::lighting::SHADOW_NORMAL_BIAS,
        }
    }
}

#[cfg(feature = "graphics")]
#[derive(Default)]
pub struct FrameTimes {
    recent: VecDeque<f64>,
    samples: u64,
    total_ms: f64,
    over_budget: u64,
}

#[cfg(feature = "graphics")]
impl FrameTimes {
    pub fn push(&mut self, ms: f64) {
        if self.recent.len() == 600 {
            self.recent.pop_front();
        }
        self.recent.push_back(ms);
        self.samples += 1;
        self.total_ms += ms;
        // 5% tolerance separates pacing jitter from material budget misses.
        self.over_budget += u64::from(ms > 1000. / 144. * 1.05);
    }
    pub fn report(&self) -> serde_json::Value {
        let mut values: Vec<_> = self.recent.iter().copied().collect();
        values.sort_by(f64::total_cmp);
        let percentile = |p: f64| {
            values
                .get(((values.len().saturating_sub(1)) as f64 * p).round() as usize)
                .copied()
        };
        serde_json::json!({"scope":"last 600 active frame intervals; first 10 launch/reset frames excluded",
            "includes_frame_cap":true, "samples":values.len(),
            "target_fps":144, "target_budget_ms":1000. / 144.,
            "all_active_samples":self.samples,
            "all_active_mean_ms":if self.samples > 0 {Some(self.total_ms / self.samples as f64)} else {None},
            "all_active_over_budget_5pct":self.over_budget,
            "min_ms":values.first(), "median_ms":percentile(0.5), "p95_ms":percentile(0.95),
            "p99_ms":percentile(0.99), "max_ms":values.last()})
    }
}

#[cfg(feature = "graphics")]
pub mod scene {
    pub use reverserally_visual::visual_shadows::Bounds;
}

#[cfg(all(test, feature = "graphics"))]
mod tests {
    use super::*;
    use bevy::prelude::*;
    #[test]
    fn world_shadow_projection_covers_bounds_at_every_time_and_resolution() {
        for size in [1., 64., 255.] {
            let bounds = scene::Bounds(
                Vec3::new(-0.8, 0., -size - 0.8),
                Vec3::new(size + 0.8, 60., 0.8),
            )
            .padded(16.);
            for hour in 0..24 {
                let sample = reverserally_engine::lighting::Lighting {
                    cycle_minutes: 1,
                    ..Default::default()
                }
                .sample(hour * 250, 0.);
                let rotation = Transform::from_translation(Vec3::from_array(sample.direction))
                    .looking_at(Vec3::ZERO, Vec3::Y)
                    .rotation;
                for resolution in [512, 1024, 2048, 4096] {
                    let cascade = bounds.cascade(rotation, resolution);
                    assert!(cascade.clip_from_world.is_finite());
                    let inverse = cascade.world_from_cascade * cascade.clip_from_cascade.inverse();
                    assert!((cascade.clip_from_world * inverse).abs_diff_eq(Mat4::IDENTITY, 1e-4));
                    for x in [bounds.0.x, bounds.1.x] {
                        for y in [bounds.0.y, bounds.1.y] {
                            for z in [bounds.0.z, bounds.1.z] {
                                let clip =
                                    cascade.clip_from_world.project_point3(Vec3::new(x, y, z));
                                assert!(
                                    clip.x.abs() <= 1.00001
                                        && clip.y.abs() <= 1.00001
                                        && (-1e-5..=1.00001).contains(&clip.z),
                                    "clipped {size}/{hour}/{resolution}: {clip:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
