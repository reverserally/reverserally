//! Persistent game preferences, independent of rendering and the running world.
use crate::{
    assets::{records::read_bounded, sha256},
    physics::world::Settings as Consumables,
};
use anyhow::{Context, Result, ensure};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShadowMode {
    Off,
    Simple,
    #[default]
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TerrainFilter {
    Classic,
    Textured,
    Smooth,
    Nearest,
}
impl TerrainFilter {
    /// GR1 presentation options leave GR2's native 2048² terrain unchanged.
    pub fn for_surface(self, cells: usize) -> Self {
        if cells == crate::terrain_data::MAX_SURFACE_CELLS {
            Self::Smooth
        } else {
            self
        }
    }
}

#[cfg(test)]
mod terrain_filter_tests {
    use super::TerrainFilter::*;

    #[test]
    fn gr1_filters_leave_native_gr2_presentation_unchanged() {
        let defaults = super::Graphics::default();
        assert_eq!(defaults.terrain_filter, Classic);
        assert!(!defaults.terrain_reconstruction);
        for filter in [Classic, Textured, Smooth, Nearest] {
            assert_eq!(filter.for_surface(512 * 512), filter);
            assert_eq!(filter.for_surface(2048 * 2048), Smooth);
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CarShading {
    /// GeneRally's own banded palette shading for SD bodies, desktop only.
    /// HD bodies and the browser use Simple instead.
    #[default]
    Classic,
    /// Flat faces under modern lighting.
    Simple,
    /// Authored smooth shading under modern lighting.
    Smooth,
}
impl CarShading {
    /// The normals lit car materials use. Classic's palette shading reads its
    /// own vertex data, so its lit fallback (HD, browser) keeps Simple normals.
    pub fn normals(self) -> Self {
        match self {
            Self::Smooth => Self::Smooth,
            Self::Simple | Self::Classic => Self::Simple,
        }
    }
}
/// How GR1 and GR2 trees, bushes, hedges, cacti and wooden scenery are drawn. GR1 hay
/// bales always speckle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Foliage {
    /// GeneRally's two-tone palette speckle.
    #[default]
    Classic,
    /// Flat palette colours under modern lighting.
    Simple,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Skybox {
    #[default]
    Classic,
    Enhanced,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WheelOverride {
    #[default]
    Off,
    Sphere,
    Cylinder,
}

pub use reverserally_physics::types::{ForceObjectStyle, RallySettings};

impl WheelOverride {
    pub fn resolve(
        self,
        authored: crate::assets::car_hd::WheelStyle,
    ) -> crate::assets::car_hd::WheelStyle {
        use crate::assets::car_hd::WheelStyle;
        match self {
            Self::Off => authored,
            Self::Sphere => WheelStyle::Sphere,
            Self::Cylinder => WheelStyle::Cylinder,
        }
    }
}

/// One car's look. Unset choices follow the graphics options, so only what
/// was changed is saved, launched and recorded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hd_model: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheels: Option<WheelOverride>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hd_head: Option<bool>,
    /// The HD texture atlas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub textures: Option<bool>,
}

/// Resolved HD body, wheel override, HD head and HD texture, in that order.
pub type CarStyleChoice = (bool, WheelOverride, bool, bool);

impl CarStyle {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn resolve(self, defaults: CarStyleChoice) -> CarStyleChoice {
        (
            self.hd_model.unwrap_or(defaults.0),
            self.wheels.unwrap_or(defaults.1),
            self.hd_head.unwrap_or(defaults.2),
            self.textures.unwrap_or(defaults.3),
        )
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Antialiasing {
    #[default]
    Off,
    Fxaa,
    Msaa2,
    Msaa4,
    Msaa8,
}
impl Antialiasing {
    pub fn msaa_samples(self) -> u32 {
        match self {
            Self::Off | Self::Fxaa => 1,
            Self::Msaa2 => 2,
            Self::Msaa4 => 4,
            Self::Msaa8 => 8,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FpsDisplay {
    Off,
    Number,
    #[default]
    Graph,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CameraMode {
    Track,
    Follow,
    Custom,
    Preset,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    Windowed,
    #[default]
    WindowedFullscreen,
    Fullscreen,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowsGraphicsBackend {
    #[default]
    Auto,
    Dx12,
    Vulkan,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub mode: WindowMode,
    pub resolution: [u32; 2],
    pub maximized: bool,
    /// Off, an offline session, its countdown, replay playback and sound keep
    /// running without focus; only input stops. Android always pauses.
    pub pause_on_focus_loss: bool,
}
impl Default for Window {
    fn default() -> Self {
        Self {
            mode: WindowMode::WindowedFullscreen,
            resolution: [1280, 800],
            maximized: false,
            pause_on_focus_loss: true,
        }
    }
}
mod visual_effects;
pub use visual_effects::{Grade, VisualEffects};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Graphics {
    pub looks: VisualEffects,
    #[serde(default)]
    pub windows_backend: WindowsGraphicsBackend,
    #[serde(deserialize_with = "Option::deserialize")]
    pub palette: Option<PathBuf>,
    pub terrain_filter: TerrainFilter,
    pub terrain_reconstruction: bool,
    pub car_shading: CarShading,
    pub hd_cars: bool,
    pub default_wheel_style: WheelOverride,
    pub default_sd_head: bool,
    pub hd_car_textures: bool,
    /// Standard tyres and SD heads as spheres; off draws the original's flat circles.
    pub real_spheres: bool,
    pub foliage: Foliage,
    /// Shadows of the track's scenery and terrain.
    pub shadow_mode: ShadowMode,
    /// Shadows of race cars; Simple draws each car file's shadow polygons.
    pub car_shadow_mode: ShadowMode,
    pub headlights: bool,
    pub brake_lights: bool,
    pub antialiasing: Antialiasing,
    pub shadow_map_size: u32,
    pub anisotropy: u16,
    /// Most lines along the 3D scene's shorter edge, or 0 for the display's
    /// own resolution. HUD, menus, text and touch controls stay native.
    pub scene_resolution: u32,
    pub render_fps: u32,
    pub vsync: bool,
    pub show_fps: FpsDisplay,
    /// Presentation-only land, trees and water beyond the track square.
    pub outside_world: bool,
    pub skybox: Skybox,
    /// Draw the wall around the track square; cars stop at the edge either way.
    pub boundary_wall: bool,
}
impl Default for Graphics {
    fn default() -> Self {
        Self {
            windows_backend: WindowsGraphicsBackend::Auto,
            palette: None,
            terrain_filter: TerrainFilter::Classic,
            terrain_reconstruction: false,
            car_shading: CarShading::Classic,
            hd_cars: false,
            default_wheel_style: WheelOverride::Off,
            default_sd_head: false,
            hd_car_textures: true,
            real_spheres: false,
            foliage: Foliage::Classic,
            shadow_mode: ShadowMode::Full,
            car_shadow_mode: ShadowMode::Full,
            headlights: true,
            brake_lights: true,
            antialiasing: Antialiasing::Off,
            shadow_map_size: 2048,
            anisotropy: 4,
            looks: VisualEffects::default(),
            scene_resolution: 0,
            render_fps: 0,
            vsync: true,
            show_fps: FpsDisplay::Graph,
            outside_world: false,
            skybox: Skybox::Classic,
            boundary_wall: true,
        }
    }
}

#[cfg(test)]
mod defaults_tests {
    use super::*;

    #[test]
    fn skybox_upgrades_to_classic_and_keeps_enhanced_on_reopen() {
        assert_eq!(Graphics::default().skybox, Skybox::Classic);
        assert_eq!(default_value().unwrap()["graphics"]["skybox"], "classic");
        let stored = serde_json::from_str(include_str!(concat!(
            env!("GAME_ROOT"),
            "/tests/fixtures/data-0.6.4/settings/settings.json"
        )))
        .unwrap();
        let mut upgraded = FORMAT.upgrade(stored).unwrap();
        assert_eq!(upgraded["graphics"]["skybox"], "classic");
        upgraded["graphics"]["skybox"] = "enhanced".into();
        let mut reopened = FORMAT.upgrade(upgraded).unwrap();
        let settings: GameSettings = serde_json::from_value(reopened.clone()).unwrap();
        assert_eq!(settings.graphics.skybox, Skybox::Enhanced);
        reopened["graphics"]["skybox"] = "unknown".into();
        assert!(serde_json::from_value::<GameSettings>(reopened).is_err());
    }

    #[test]
    fn boundary_wall_defaults_shown_upgrades_shown_and_is_required() {
        let mut value = default_value().unwrap();
        assert_eq!(value["graphics"]["boundary_wall"], true);
        assert!(Graphics::default().boundary_wall);
        for stored in [
            include_str!(concat!(
                env!("GAME_ROOT"),
                "/tests/fixtures/data-0.5.0/settings/settings.json"
            )),
            include_str!(concat!(
                env!("GAME_ROOT"),
                "/tests/fixtures/data-0.5.1/settings/settings.json"
            )),
        ] {
            let stored: Value = serde_json::from_str(stored).unwrap();
            assert!(stored["graphics"].get("boundary_wall").is_none());
            let upgraded = FORMAT.upgrade(stored).unwrap();
            let settings: GameSettings = serde_json::from_value(upgraded).unwrap();
            assert!(settings.graphics.boundary_wall);
        }
        // A development stamp reruns the step, which keeps a saved choice.
        value["graphics"]["boundary_wall"] = serde_json::json!(false);
        let upgraded = FORMAT.upgrade(value.clone()).unwrap();
        assert_eq!(upgraded["graphics"]["boundary_wall"], false);
        let mut missing = value.clone();
        missing["graphics"]
            .as_object_mut()
            .unwrap()
            .remove("boundary_wall");
        assert!(serde_json::from_value::<GameSettings>(missing).is_err());
        value["graphics"]["boundary_wall"] = serde_json::json!("off");
        assert!(serde_json::from_value::<GameSettings>(value.clone()).is_err());
        value["graphics"] = Value::Null;
        value["schema_version"] = serde_json::json!("0.5.1");
        assert!(FORMAT.upgrade(value).is_err());
    }

    #[test]
    fn the_old_default_wave_time_upgrades_to_auto_and_other_times_stay() {
        use crate::physics::start_grid::{WaveChoice, WaveTime};
        let mut value = default_value().unwrap();
        assert_eq!(value["game"]["extended_grid_wave_time"], "auto");
        assert_eq!(Game::default().extended_grid_wave_time, WaveChoice::Auto);
        for stored in [
            include_str!(concat!(
                env!("GAME_ROOT"),
                "/tests/fixtures/data-0.6.0/settings/settings.json"
            )),
            include_str!(concat!(
                env!("GAME_ROOT"),
                "/tests/fixtures/data-0.6.2/settings/settings.json"
            )),
        ] {
            let stored: Value = serde_json::from_str(stored).unwrap();
            assert_eq!(stored["game"]["extended_grid_wave_time"], 2.1);
            let upgraded = FORMAT.upgrade(stored.clone()).unwrap();
            assert_eq!(upgraded["game"]["extended_grid_wave_time"], "auto");
            let mut tuned = stored;
            tuned["game"]["extended_grid_wave_time"] = serde_json::json!(2.6);
            let settings: GameSettings =
                serde_json::from_value(FORMAT.upgrade(tuned).unwrap()).unwrap();
            assert_eq!(
                settings.game.extended_grid_wave_time,
                WaveChoice::Fixed(WaveTime::try_from(2.6).unwrap())
            );
        }
        // A development stamp reruns the step, which keeps 2.1 s chosen there.
        value["game"]["extended_grid_wave_time"] = serde_json::json!(2.1);
        let upgraded = FORMAT.upgrade(value.clone()).unwrap();
        assert_eq!(upgraded["game"]["extended_grid_wave_time"], 2.1);
        for invalid in [
            serde_json::json!("fast"),
            serde_json::json!(0.25),
            serde_json::json!(3.1),
            Value::Null,
        ] {
            value["game"]["extended_grid_wave_time"] = invalid;
            assert!(serde_json::from_value::<GameSettings>(value.clone()).is_err());
        }
    }

    #[test]
    fn scene_resolution_upgrades_to_what_each_platform_drew_and_is_validated() {
        let mut value = default_value().unwrap();
        assert_eq!(value["graphics"]["scene_resolution"], 0);
        assert_eq!(Graphics::default().scene_resolution, 0);
        for stored in [
            include_str!(concat!(
                env!("GAME_ROOT"),
                "/tests/fixtures/data-0.6.0/settings/settings.json"
            )),
            include_str!(concat!(
                env!("GAME_ROOT"),
                "/tests/fixtures/data-0.6.2/settings/settings.json"
            )),
        ] {
            let stored: Value = serde_json::from_str(stored).unwrap();
            assert!(stored["graphics"].get("scene_resolution").is_none());
            let settings: GameSettings =
                serde_json::from_value(FORMAT.upgrade(stored.clone()).unwrap()).unwrap();
            assert_eq!(settings.graphics.scene_resolution, 0);
            // Android drew its scene at 720 lines before the setting existed.
            let mut android = stored.as_object().unwrap().clone();
            add_scene_resolution(&mut android, true).unwrap();
            assert_eq!(
                android["graphics"]["scene_resolution"],
                ANDROID_SCENE_RESOLUTION
            );
        }
        // A development stamp reruns the step, which keeps a saved choice.
        value["graphics"]["scene_resolution"] = serde_json::json!(540);
        let upgraded = FORMAT.upgrade(value.clone()).unwrap();
        assert_eq!(upgraded["graphics"]["scene_resolution"], 540);
        let mut android = value.as_object().unwrap().clone();
        add_scene_resolution(&mut android, true).unwrap();
        assert_eq!(android["graphics"]["scene_resolution"], 540);
        for resolution in SCENE_RESOLUTIONS {
            value["graphics"]["scene_resolution"] = serde_json::json!(resolution);
            let settings: GameSettings = serde_json::from_value(value.clone()).unwrap();
            settings.validate().unwrap();
        }
        for invalid in [1, 360, 719, 2160] {
            value["graphics"]["scene_resolution"] = serde_json::json!(invalid);
            let settings: GameSettings = serde_json::from_value(value.clone()).unwrap();
            assert!(settings.validate().is_err(), "{invalid}");
        }
        for invalid in [
            Value::Null,
            serde_json::json!("720p"),
            serde_json::json!(-1),
        ] {
            value["graphics"]["scene_resolution"] = invalid;
            assert!(serde_json::from_value::<GameSettings>(value.clone()).is_err());
        }
        value["graphics"]
            .as_object_mut()
            .unwrap()
            .remove("scene_resolution");
        assert!(serde_json::from_value::<GameSettings>(value).is_err());
    }

    #[test]
    fn windows_backend_is_optional_but_explicit_values_are_validated() {
        let mut value: Value = serde_json::from_str(DEFAULT_JSON).unwrap();
        assert!(value["graphics"].get("windows_backend").is_none());
        assert_eq!(
            serde_json::from_value::<GameSettings>(value.clone())
                .unwrap()
                .graphics
                .windows_backend,
            WindowsGraphicsBackend::Auto
        );
        for backend in ["auto", "dx12", "vulkan"] {
            value["graphics"]["windows_backend"] = serde_json::json!(backend);
            assert!(serde_json::from_value::<GameSettings>(value.clone()).is_ok());
        }
        for invalid in [
            Value::Null,
            serde_json::json!("automatic"),
            serde_json::json!(12),
        ] {
            value["graphics"]["windows_backend"] = invalid;
            assert!(serde_json::from_value::<GameSettings>(value.clone()).is_err());
        }
    }

    #[test]
    fn saved_dx12_from_0_5_0_and_0_5_1_returns_to_auto() {
        for stored in [
            include_str!(concat!(
                env!("GAME_ROOT"),
                "/tests/fixtures/data-0.5.0/settings/settings.json"
            )),
            include_str!(concat!(
                env!("GAME_ROOT"),
                "/tests/fixtures/data-0.5.1/settings/settings.json"
            )),
        ] {
            let stored: Value = serde_json::from_str(stored).unwrap();
            for (saved, upgraded) in [("dx12", "auto"), ("vulkan", "vulkan"), ("auto", "auto")] {
                let mut old = stored.clone();
                old["graphics"]["windows_backend"] = serde_json::json!(saved);
                let value = FORMAT.upgrade(old).unwrap();
                assert_eq!(value["graphics"]["windows_backend"], upgraded);
                serde_json::from_value::<GameSettings>(value).unwrap();
            }
            let mut unset = stored;
            unset["graphics"]
                .as_object_mut()
                .unwrap()
                .remove("windows_backend");
            let value = FORMAT.upgrade(unset).unwrap();
            assert!(value["graphics"].get("windows_backend").is_none());
        }
        // This build's own stamp reruns the step under development; a DX12
        // chosen here stays.
        let mut chosen = default_value().unwrap();
        chosen["graphics"]["windows_backend"] = serde_json::json!("dx12");
        let value = FORMAT.upgrade(chosen).unwrap();
        assert_eq!(value["graphics"]["windows_backend"], "dx12");
    }

    #[test]
    fn rally_settings_require_explicit_fields_and_bounded_intervals() {
        let mut settings = defaults().unwrap();
        for seconds in [1., 2., 3., 4., 10., 20.] {
            settings.game.rally.start_interval = seconds;
            settings.validate().unwrap();
        }
        for seconds in [0., 0.5, 2.1, 3.1, 21., f64::NAN, f64::INFINITY] {
            settings.game.rally.start_interval = seconds;
            assert!(settings.validate().is_err());
        }
        let mut value = serde_json::to_value(defaults().unwrap()).unwrap();
        value["game"].as_object_mut().unwrap().remove("rally");
        assert!(serde_json::from_value::<GameSettings>(value).is_err());
        assert!(
            serde_json::from_value::<RallySettings>(serde_json::json!({"enabled":true})).is_err()
        );
    }

    #[test]
    fn frame_cap_defaults_off_and_accepts_only_zero_or_ten_to_360() {
        for mut settings in [GameSettings::default(), defaults().unwrap()] {
            assert_eq!(settings.graphics.render_fps, 0);
            for fps in [0, 10, 144, 360] {
                settings.graphics.render_fps = fps;
                settings.validate().unwrap();
            }
            for fps in [1, 9, 361] {
                settings.graphics.render_fps = fps;
                assert!(settings.validate().is_err());
            }
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sound {
    #[serde(deserialize_with = "Option::deserialize")]
    pub pack: Option<PathBuf>,
    pub volume: u8,
    pub engine_volume: u8,
    pub ai_volume: u8,
    pub skid_volume: u8,
    pub effects_volume: u8,
    pub rain_volume: u8,
    /// Crowds, birds, insects, leaves and water around the track.
    pub ambience_volume: u8,
    /// The rush of air as a car passes something close, or the replay camera.
    pub passby_volume: u8,
    /// Hear engines, skids and impacts from the viewed car, with distance,
    /// stereo position and Doppler shift. Off plays every car at one level.
    pub spatial: bool,
    /// How far 3D sound places a car to one side, in percent. 0 keeps every
    /// car in the middle and 100 leaves a car far to one side out of the
    /// other ear.
    pub stereo_width: u8,
    /// How quickly 3D sound quietens a car with distance, in percent of the
    /// drop-off as designed. At 200 every car sounds twice as far away.
    pub distance_falloff: u8,
    /// How much 3D sound shifts a car's pitch as it closes in or moves away,
    /// in percent of the true Doppler shift.
    pub doppler: u8,
}
impl Default for Sound {
    fn default() -> Self {
        Self {
            pack: None,
            volume: 70,
            engine_volume: 100,
            ai_volume: 100,
            skid_volume: 100,
            effects_volume: 100,
            rain_volume: 100,
            ambience_volume: 70,
            passby_volume: 100,
            spatial: true,
            stereo_width: 70,
            distance_falloff: 100,
            doppler: 100,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    pub mode: CameraMode,
    pub default_preset: u32,
    pub view_height: u32,
    pub match_track_camera: bool,
    pub remember_adjustments: bool,
    pub tilt: u32,
    pub rotation: u32,
    pub dynamic_zoom: bool,
    pub dynamic_pan: bool,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            mode: CameraMode::Track,
            default_preset: 1,
            view_height: 70,
            match_track_camera: true,
            remember_adjustments: true,
            tilt: 57,
            rotation: 0,
            dynamic_zoom: false,
            dynamic_pan: false,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RaceDistance {
    #[default]
    Laps,
    Minutes,
    Kilometers,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartingOrder {
    #[default]
    Points,
    PointsReversed,
    Random,
}

/// How season AI form moves their pace: not at all, by their recent
/// finishes, or by a fresh draw before every qualifying and race.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriverForm {
    #[default]
    Off,
    Results,
    Random,
}

impl DriverForm {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Results => "Results",
            Self::Random => "Random",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualifyingDistance {
    #[default]
    Laps,
    Minutes,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualifyingStart {
    #[default]
    Flying,
    Staggered,
    Solo,
}

impl QualifyingStart {
    pub fn label(self) -> &'static str {
        match self {
            Self::Flying => "Flying",
            Self::Staggered => "Staggered",
            Self::Solo => "Solo",
        }
    }
}

/// What a missed checkpoint costs. Off and Warn keep the classic rule that
/// later checkpoints only count once the car drives back through the missed
/// one; Warn shows it to human drivers. Time penalty lets the lap continue and
/// adds time to the driver's result instead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MissedCheckpoints {
    #[default]
    Off,
    Warn,
    TimePenalty,
}

impl MissedCheckpoints {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Ignore",
            Self::Warn => "Warn",
            Self::TimePenalty => "Time penalty",
        }
    }

    /// Whether human drivers see and hear about a missed checkpoint.
    pub fn feedback(self) -> bool {
        self != Self::Off
    }

    pub fn penalties(self) -> bool {
        self == Self::TimePenalty
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QualifyingSettings {
    pub start: QualifyingStart,
    pub contact_penalty: crate::physics::scenery_penalty::SceneryPenalty,
    pub distance: QualifyingDistance,
    pub laps: u32,
    pub minutes: u32,
}
impl Default for QualifyingSettings {
    fn default() -> Self {
        Self {
            distance: QualifyingDistance::Laps,
            start: QualifyingStart::Flying,
            contact_penalty: Default::default(),
            laps: 0,
            minutes: 0,
        }
    }
}
impl QualifyingSettings {
    pub fn validate(self) -> Result<()> {
        for (name, value) in [("laps", self.laps), ("minutes", self.minutes)] {
            ensure!(
                value <= 999,
                "{name} = {value}: Qualifying lengths must be 0..999"
            );
        }
        Ok(())
    }
    pub fn enabled(self) -> bool {
        self.length().length > 0
    }
    pub fn length(self) -> QualifyingLength {
        QualifyingLength {
            distance: self.distance,
            length: match self.distance {
                QualifyingDistance::Laps => self.laps,
                QualifyingDistance::Minutes => self.minutes,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QualifyingLength {
    pub distance: QualifyingDistance,
    pub length: u32,
}
impl QualifyingLength {
    pub fn validate(self) -> Result<()> {
        ensure!(
            (1..=999).contains(&self.length),
            "Qualifying length must be 1..999"
        );
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Game {
    pub rally: RallySettings,
    pub force_object_style: ForceObjectStyle,
    pub use_track_time: bool,
    pub use_track_weather: bool,
    pub weather: crate::weather::WeatherChoice,
    pub lighting: crate::lighting::LightingChoice,
    pub reverse_track: bool,
    pub debug_controls: bool,
    pub rewind: bool,
    pub recovery: bool,
    pub ai_skill_randomisation: u8,
    pub ai_skill_mode: crate::ai_skills::Mode,
    pub ai_dynamic_baseline: u8,
    pub ai_dynamic_baseline_mode: crate::ai_skills::BaselineMode,
    pub ai_dynamic_range: crate::ai_skills::Range,
    pub ai_challenge: crate::ai_skills::Challenge,
    pub ai_race_adjustment: crate::ai_skills::Adjustment,
    pub ai_catch_up: crate::ai_skills::CatchUp,
    #[serde(deserialize_with = "Option::deserialize")]
    pub ai_consistency_override: Option<u8>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub ai_aggression_override: Option<u8>,
    pub gr2_ai_planning: crate::physics::gr2_ai::Planning,
    pub slipstream: crate::physics::slipstream::Slipstream,
    pub hotlap: bool,
    pub qualifying: QualifyingSettings,
    pub missed_checkpoints: MissedCheckpoints,
    /// Cars half a lap or more apart pass through each other in races, so a
    /// lapped car never blocks the leaders. Multiplayer races always use it.
    pub blue_flags: bool,
    pub start_finish_line: bool,
    pub draw_starting_grid: bool,
    pub extended_starting_grid: bool,
    pub rolling_start: bool,
    pub extended_grid_wave_time: crate::physics::start_grid::WaveChoice,
    pub race_laps: u32,
    pub race_distance: RaceDistance,
    pub race_minutes: u32,
    pub race_kilometers: u32,
    pub seed: u32,
    pub start_index: u32,
    pub starting_order: StartingOrder,
    /// Season AI gain or lose pace by their recent finishes or at random.
    pub driver_form: DriverForm,
}
impl Game {
    /// Resolve track defaults only at fresh session start; replay/resume use captured conditions.
    pub fn apply_track_defaults(&mut self, defaults: crate::assets::gr2::conditions::Defaults) {
        defaults.apply_to(
            &mut self.lighting.start_time,
            &mut self.weather,
            self.use_track_time,
            self.use_track_weather,
        );
    }
}
/// Editing an explicit condition switches that part of setup away from track defaults.
pub fn condition_override(pointer: &str) -> Option<&'static str> {
    if pointer == "/game/lighting/start_time" {
        Some("/game/use_track_time")
    } else {
        None
    }
}
impl Default for Game {
    fn default() -> Self {
        Self {
            rally: RallySettings::default(),
            force_object_style: ForceObjectStyle::Off,
            lighting: crate::lighting::LightingChoice::default(),
            weather: crate::weather::WeatherChoice::default(),
            use_track_time: true,
            use_track_weather: true,
            reverse_track: false,
            debug_controls: false,
            rewind: false,
            recovery: false,
            ai_skill_randomisation: 0,
            ai_skill_mode: crate::ai_skills::Mode::Dynamic,
            ai_dynamic_baseline: 100,
            ai_dynamic_baseline_mode: crate::ai_skills::BaselineMode::Auto,
            ai_dynamic_range: crate::ai_skills::Range::Medium,
            ai_challenge: crate::ai_skills::Challenge::Balanced,
            ai_race_adjustment: crate::ai_skills::Adjustment::Medium,
            ai_catch_up: crate::ai_skills::CatchUp::None,
            ai_consistency_override: None,
            ai_aggression_override: None,
            gr2_ai_planning: crate::physics::gr2_ai::Planning::Full,
            slipstream: Default::default(),
            hotlap: false,
            qualifying: QualifyingSettings::default(),
            missed_checkpoints: MissedCheckpoints::Off,
            blue_flags: false,
            start_finish_line: false,
            draw_starting_grid: false,
            extended_starting_grid: false,
            rolling_start: false,
            extended_grid_wave_time: Default::default(),
            race_laps: 3,
            race_distance: RaceDistance::Laps,
            race_minutes: 3,
            race_kilometers: 3,
            seed: 0,
            start_index: 0,
            starting_order: StartingOrder::Points,
            driver_form: DriverForm::Off,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Points {
    pub positions: [u32; crate::physics::world::MAX_DRIVERS],
    pub fastest_lap: u32,
    pub lead_lap: u32,
    pub most_laps_led: u32,
    /// Bonus for the qualifying pole-sitter who finishes. Files written
    /// before this award read it as zero.
    #[serde(default)]
    pub pole: u32,
}
impl Default for Points {
    fn default() -> Self {
        Self {
            positions: [
                10, 6, 4, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            fastest_lap: 1,
            lead_lap: 0,
            most_laps_led: 0,
            pole: 0,
        }
    }
}
impl Points {
    pub fn validate(&self) -> Result<()> {
        for (index, value) in self.positions.iter().enumerate() {
            ensure!(
                *value <= 100,
                "positions[{index}] = {value}: Position and fastest-lap points must be 0..100"
            );
        }
        ensure!(
            self.fastest_lap <= 100,
            "fastest_lap = {}: Position and fastest-lap points must be 0..100",
            self.fastest_lap
        );
        ensure!(
            self.lead_lap <= 100,
            "lead_lap = {}: Lead-a-lap points must be 0..100",
            self.lead_lap
        );
        ensure!(
            self.most_laps_led <= 100,
            "most_laps_led = {}: Most-laps-led points must be 0..100",
            self.most_laps_led
        );
        ensure!(
            self.pole <= 100,
            "pole = {}: Pole-position points must be 0..100",
            self.pole
        );
        Ok(())
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assets {
    #[serde(deserialize_with = "Option::deserialize")]
    pub root: Option<PathBuf>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectTuning {
    pub enabled: bool,
    pub amount: f32,
    pub size: f32,
    pub wake_seconds: f32,
    pub opacity: f32,
    pub lift: f32,
    pub flow: bool,
    pub stream: bool,
}
impl Default for EffectTuning {
    fn default() -> Self {
        Self {
            enabled: true,
            amount: 2.,
            size: 1.75,
            wake_seconds: 2.4,
            opacity: 0.6,
            lift: 1.,
            flow: true,
            stream: true,
        }
    }
}
impl EffectTuning {
    pub fn smoke_default() -> Self {
        Self {
            wake_seconds: 1.6,
            ..Self::default()
        }
    }
}
pub const MAX_EFFECT_AMOUNT: f32 = 4.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmokeDustStyle {
    #[default]
    Modern,
    Classic,
}

/// A single density control; shape, color and lifetime use the tuned preset.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectAmount {
    pub amount: f32,
}
impl Default for EffectAmount {
    fn default() -> Self {
        Self { amount: 2. }
    }
}
impl EffectAmount {
    pub fn tuning(self) -> EffectTuning {
        EffectTuning {
            amount: self.amount,
            ..EffectTuning::default()
        }
    }
    pub fn smoke_tuning(self) -> EffectTuning {
        EffectTuning {
            amount: self.amount,
            ..EffectTuning::smoke_default()
        }
    }
    fn validate(self) -> Result<()> {
        ensure!(
            self.amount.is_finite() && (0. ..=MAX_EFFECT_AMOUNT).contains(&self.amount),
            "Effect amount {} outside supported limits; expected 0..{MAX_EFFECT_AMOUNT}",
            self.amount
        );
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effects {
    pub smoke_dust_style: SmokeDustStyle,
    /// Classic particle size as a percentage of its default world-space size.
    pub particle_size: u16,
    pub dust: EffectAmount,
    pub smoke: EffectAmount,
    pub water: EffectAmount,
    pub hud: bool,
    pub weather_forecast: bool,
    pub show_replay_controls: bool,
    pub hud_style: HudStyle,
    pub hud_corner: HudCorner,
    /// Where the modern HUD shows each local driver's own row.
    pub hud_player_rows: HudPlayerRows,
    pub hud_positions: HudPositions,
    pub hud_gap: HudGap,
    /// Zero displays the whole field.
    pub hud_car_limit: u8,
    /// Modern HUD size as a percentage of its fitted default size.
    pub hud_scale: u16,
    /// Persistent captured short names above cars.
    #[serde(default)]
    pub car_name_labels: bool,
    /// Fuel, tyre and damage meters beside a local human's car during service.
    /// The pit compound choice still shows when this is off.
    pub pit_meter: bool,
    /// Floating car HUD size, independent of the modern leaderboard.
    pub car_hud_scale: u16,
    /// Run live driving at quarter speed while a floating car HUD key is held.
    pub car_hud_slow_motion: bool,
    /// When sessions show the adaptive AI's estimate of the player's skill.
    /// Calibration sessions always show it.
    pub skill_estimate: SkillEstimate,
    /// Each AI's captured skill, and its driver form, on the briefing and
    /// results screens.
    pub show_ai_skills: bool,
}
impl Default for Effects {
    fn default() -> Self {
        Self {
            smoke_dust_style: SmokeDustStyle::Modern,
            particle_size: 100,
            dust: EffectAmount::default(),
            smoke: EffectAmount::default(),
            water: EffectAmount::default(),
            hud: true,
            weather_forecast: true,
            show_replay_controls: true,
            hud_style: HudStyle::Automatic,
            hud_corner: HudCorner::TopLeft,
            hud_player_rows: HudPlayerRows::Leaderboard,
            hud_positions: HudPositions::Checkpoint,
            hud_gap: HudGap::Off,
            hud_car_limit: 0,
            hud_scale: 100,
            car_name_labels: false,
            pit_meter: true,
            car_hud_scale: 100,
            car_hud_slow_motion: true,
            skill_estimate: SkillEstimate::default(),
            show_ai_skills: false,
        }
    }
}

#[cfg(test)]
mod player_row_tests {
    use serde_json::{Value, json};

    #[test]
    fn settings_from_0_5_0_keep_player_rows_in_the_leaderboard() {
        let stored: Value = serde_json::from_slice(
            &std::fs::read(concat!(
                env!("GAME_ROOT"),
                "/tests/fixtures/data-0.5.0/settings/settings.json"
            ))
            .unwrap(),
        )
        .unwrap();
        assert!(stored["effects"].get("hud_player_rows").is_none());
        let upgraded = super::FORMAT.upgrade(stored.clone()).unwrap();
        assert_eq!(upgraded["effects"]["hud_player_rows"], "leaderboard");
        let settings: super::GameSettings = serde_json::from_value(upgraded.clone()).unwrap();
        assert_eq!(
            settings.effects.hud_player_rows,
            super::HudPlayerRows::Leaderboard
        );
        // Keep earlier steps independent of later defaults.
        let mut expected = stored.clone();
        expected["window"]["pause_on_focus_loss"] = json!(true);
        expected["schema_version"] = upgraded["schema_version"].clone();
        expected["effects"]["hud_player_rows"] = json!("leaderboard");
        expected["effects"]["pit_meter"] = json!(true);
        expected["effects"]["show_ai_skills"] = json!(false);
        let game = expected["game"].as_object_mut().unwrap();
        assert_eq!(game.remove("checkpoint_feedback"), Some(json!(false)));
        game.insert("missed_checkpoints".into(), json!("off"));
        game.insert("driver_form".into(), json!("off"));
        game.insert("blue_flags".into(), json!(false));
        expected["graphics"]["boundary_wall"] = json!(true);
        expected["graphics"]["skybox"] = json!("classic");
        expected["stick_deadzone"] = json!(0);
        expected["camera"]["match_track_camera"] = json!(true);
        expected["camera"]["remember_adjustments"] = json!(true);
        expected["sound"]["ambience_volume"] = json!(70);
        expected["sound"]["passby_volume"] = json!(100);
        expected["consumables"]["terminal_damage"] = json!(false);
        expected["graphics"]["car_shadow_mode"] = expected["graphics"]["shadow_mode"].clone();
        expected["graphics"]["looks"] = json!(super::VisualEffects::default());
        expected["graphics"]["scene_resolution"] = json!(0);
        expected["game"]["extended_grid_wave_time"] = json!("auto");
        expected["keybinds"]["lobby_edit"] = json!(["KeyE"]);
        assert_eq!(upgraded, expected);
        assert_eq!(super::FORMAT.upgrade(upgraded.clone()).unwrap(), upgraded);
        let mut chosen = stored;
        chosen["effects"]["hud_player_rows"] = json!("bottom_left");
        assert_eq!(
            super::FORMAT.upgrade(chosen).unwrap()["effects"]["hud_player_rows"],
            "bottom_left"
        );
        assert!(
            super::FORMAT
                .upgrade(json!({"schema_version": "0.5.0", "effects": []}))
                .is_err()
        );
    }

    #[test]
    fn settings_from_0_5_2_gain_driver_form_ai_skills_and_terminal_damage_off() {
        let stored: Value = serde_json::from_str(include_str!(concat!(
            env!("GAME_ROOT"),
            "/tests/fixtures/data-0.5.2/settings/settings.json"
        )))
        .unwrap();
        assert!(stored["game"].get("driver_form").is_none());
        let upgraded = super::FORMAT.upgrade(stored.clone()).unwrap();
        let mut expected = stored;
        expected["schema_version"] = upgraded["schema_version"].clone();
        expected["window"]["pause_on_focus_loss"] = json!(true);
        expected["game"]["driver_form"] = json!("off");
        expected["game"]["blue_flags"] = json!(false);
        expected["effects"]["show_ai_skills"] = json!(false);
        expected["sound"]["ambience_volume"] = json!(70);
        expected["sound"]["passby_volume"] = json!(100);
        expected["consumables"]["terminal_damage"] = json!(false);
        expected["graphics"]["car_shadow_mode"] = json!("full");
        expected["graphics"]["skybox"] = json!("classic");
        expected["stick_deadzone"] = json!(0);
        expected["camera"]["match_track_camera"] = json!(true);
        expected["camera"]["remember_adjustments"] = json!(true);
        expected["graphics"]["looks"] = json!(super::VisualEffects::default());
        expected["graphics"]["scene_resolution"] = json!(0);
        expected["game"]["extended_grid_wave_time"] = json!("auto");
        expected["keybinds"]["lobby_edit"] = json!(["KeyE"]);
        assert_eq!(upgraded, expected);
        let settings: super::GameSettings = serde_json::from_value(upgraded.clone()).unwrap();
        assert_eq!(settings.game.driver_form, super::DriverForm::Off);
        assert!(!settings.effects.show_ai_skills);
        assert!(!settings.consumables.terminal_damage);
        // A development build reruns the step and keeps the choices.
        let mut chosen = upgraded;
        chosen["camera"]["match_track_camera"] = json!(false);
        chosen["camera"]["remember_adjustments"] = json!(false);
        chosen["game"]["driver_form"] = json!("results");
        chosen["effects"]["show_ai_skills"] = json!(true);
        chosen["consumables"]["terminal_damage"] = json!(true);
        chosen["graphics"]["car_shadow_mode"] = json!("off");
        assert_eq!(super::FORMAT.upgrade(chosen.clone()).unwrap(), chosen);
    }

    #[test]
    fn classic_effects_upgrade_preserves_existing_graphics_and_new_choices() {
        let stored: Value = serde_json::from_str(include_str!(concat!(
            env!("GAME_ROOT"),
            "/tests/fixtures/data-0.6.3/settings/settings.json"
        )))
        .unwrap();
        let mut upgraded = super::FORMAT.upgrade(stored.clone()).unwrap();
        assert_eq!(
            upgraded["graphics"]["looks"],
            json!(super::VisualEffects::default())
        );
        for (key, old) in stored["graphics"].as_object().unwrap() {
            assert_eq!(upgraded["graphics"][key], *old);
        }
        upgraded["graphics"]["looks"]["god_rays"] = json!(true);
        assert_eq!(super::FORMAT.upgrade(upgraded.clone()).unwrap(), upgraded);
        // Earlier development builds saved Illuminated spray.
        let mut withdrawn = upgraded.clone();
        withdrawn["schema_version"] = json!("0.6.4-dev");
        withdrawn["graphics"]["looks"]["spray"] = json!(true);
        let reread = super::FORMAT.upgrade(withdrawn).unwrap();
        assert_eq!(reread, upgraded);
        serde_json::from_value::<super::GameSettings>(reread).unwrap();
    }

    #[test]
    fn lobby_edit_shortcut_from_0_6_3_is_e_and_unbound_on_controllers() {
        let mut stored: Value = serde_json::from_str(include_str!(concat!(
            env!("GAME_ROOT"),
            "/tests/fixtures/data-0.6.3/settings/settings.json"
        )))
        .unwrap();
        assert!(stored["keybinds"].get("lobby_edit").is_none());
        stored["keybinds"]["controllers"]["2"] = json!(crate::keybinds::controller_defaults(1));
        stored["keybinds"]["controllers"]["2"]
            .as_object_mut()
            .unwrap()
            .remove("lobby_edit");
        let upgraded = super::FORMAT.upgrade(stored).unwrap();
        assert_eq!(upgraded["keybinds"]["lobby_edit"], json!(["KeyE"]));
        assert_eq!(
            upgraded["keybinds"]["controllers"]["2"]["lobby_edit"],
            json!([])
        );
        serde_json::from_value::<super::GameSettings>(upgraded.clone())
            .unwrap()
            .validate()
            .unwrap();
        // A development build reruns the step and keeps a rebinding.
        let mut rebound = upgraded;
        rebound["keybinds"]["lobby_edit"] = json!(["KeyT"]);
        rebound["keybinds"]["controllers"]["2"]["lobby_edit"] = json!(["Pad2:North"]);
        assert_eq!(super::FORMAT.upgrade(rebound.clone()).unwrap(), rebound);
    }

    #[test]
    fn driver_form_from_0_6_2_becomes_a_choice() {
        let stored: Value = serde_json::from_str(include_str!(concat!(
            env!("GAME_ROOT"),
            "/tests/fixtures/data-0.6.2/settings/settings.json"
        )))
        .unwrap();
        assert_eq!(stored["game"]["driver_form"], false);
        let upgraded = super::FORMAT.upgrade(stored.clone()).unwrap();
        let settings: super::GameSettings = serde_json::from_value(upgraded.clone()).unwrap();
        assert_eq!(settings.game.driver_form, super::DriverForm::Off);
        let mut on = stored;
        on["game"]["driver_form"] = json!(true);
        let on = super::FORMAT.upgrade(on).unwrap();
        assert_eq!(on["game"]["driver_form"], "results");
        // A development build reruns the step and keeps the choice.
        let mut random = upgraded;
        random["game"]["driver_form"] = json!("random");
        assert_eq!(super::FORMAT.upgrade(random.clone()).unwrap(), random);
    }

    #[test]
    fn car_shadows_from_0_5_2_start_as_the_saved_shadow_mode() {
        let stored: Value = serde_json::from_str(include_str!(concat!(
            env!("GAME_ROOT"),
            "/tests/fixtures/data-0.5.2/settings/settings.json"
        )))
        .unwrap();
        for mode in [
            super::ShadowMode::Off,
            super::ShadowMode::Simple,
            super::ShadowMode::Full,
        ] {
            let mut old = stored.clone();
            old["graphics"]["shadow_mode"] = json!(mode);
            let upgraded = super::FORMAT.upgrade(old).unwrap();
            let settings: super::GameSettings = serde_json::from_value(upgraded).unwrap();
            assert_eq!(settings.graphics.shadow_mode, mode);
            assert_eq!(settings.graphics.car_shadow_mode, mode);
        }
        let mut missing = stored;
        missing["graphics"]
            .as_object_mut()
            .unwrap()
            .remove("shadow_mode");
        let upgraded = super::FORMAT.upgrade(missing).unwrap();
        assert!(upgraded["graphics"].get("car_shadow_mode").is_none());
        assert!(serde_json::from_value::<super::GameSettings>(upgraded).is_err());
    }

    #[test]
    fn checkpoint_feedback_from_0_5_0_and_0_5_1_becomes_the_missed_checkpoint_rule() {
        for stored in [
            include_str!(concat!(
                env!("GAME_ROOT"),
                "/tests/fixtures/data-0.5.0/settings/settings.json"
            )),
            include_str!(concat!(
                env!("GAME_ROOT"),
                "/tests/fixtures/data-0.5.1/settings/settings.json"
            )),
        ] {
            let stored: Value = serde_json::from_str(stored).unwrap();
            for (feedback, rule) in [
                (false, super::MissedCheckpoints::Off),
                (true, super::MissedCheckpoints::Warn),
            ] {
                let mut old = stored.clone();
                old["game"]["checkpoint_feedback"] = json!(feedback);
                let upgraded = super::FORMAT.upgrade(old).unwrap();
                assert!(upgraded["game"].get("checkpoint_feedback").is_none());
                let settings: super::GameSettings = serde_json::from_value(upgraded).unwrap();
                assert_eq!(settings.game.missed_checkpoints, rule);
            }
            let mut invalid = stored;
            invalid["game"]["checkpoint_feedback"] = json!("yes");
            assert!(super::FORMAT.upgrade(invalid).is_err());
        }
    }

    #[test]
    fn current_settings_require_a_known_player_row_placement() {
        let mut document = serde_json::to_value(super::defaults().unwrap()).unwrap();
        assert_eq!(document["effects"]["hud_player_rows"], "leaderboard");
        for (value, placement) in [
            ("bottom", super::HudPlayerRows::Bottom),
            ("bottom_right", super::HudPlayerRows::BottomRight),
            ("off", super::HudPlayerRows::Off),
        ] {
            document["effects"]["hud_player_rows"] = json!(value);
            let settings: super::GameSettings = serde_json::from_value(document.clone()).unwrap();
            assert_eq!(settings.effects.hud_player_rows, placement);
        }
        document["effects"]["hud_player_rows"] = json!("top");
        assert!(serde_json::from_value::<super::GameSettings>(document.clone()).is_err());
        document["effects"]
            .as_object_mut()
            .unwrap()
            .remove("hud_player_rows");
        assert!(serde_json::from_value::<super::GameSettings>(document).is_err());
    }
}

#[cfg(test)]
mod pit_meter_tests {
    use serde_json::json;

    #[test]
    fn settings_from_0_5_0_gain_a_shown_pit_meter_and_keep_a_saved_choice() {
        let mut document = super::default_value().unwrap();
        document["schema_version"] = json!("0.5.0");
        let effects = document["effects"].as_object_mut().unwrap();
        effects.remove("pit_meter");
        let upgraded = super::FORMAT.upgrade(document.clone()).unwrap();
        assert_eq!(upgraded["effects"]["pit_meter"], true);
        let settings: super::GameSettings = serde_json::from_value(upgraded).unwrap();
        assert!(settings.effects.pit_meter);
        // A development stamp reruns the step, which keeps what it wrote.
        document["effects"]["pit_meter"] = json!(false);
        let upgraded = super::FORMAT.upgrade(document.clone()).unwrap();
        assert_eq!(upgraded["effects"]["pit_meter"], false);
        // The current format requires the field.
        let mut current = super::default_value().unwrap();
        current["effects"]
            .as_object_mut()
            .unwrap()
            .remove("pit_meter");
        assert!(serde_json::from_value::<super::GameSettings>(current).is_err());
        document["effects"] = json!(null);
        assert!(super::FORMAT.upgrade(document).is_err());
    }
}

#[cfg(test)]
mod focus_pause_tests {
    use serde_json::{Value, json};

    #[test]
    fn stored_settings_keep_pausing_on_focus_loss_and_keep_a_saved_choice() {
        for stored in [
            include_str!("../../../tests/fixtures/data-0.5.0/settings/settings.json"),
            include_str!("../../../tests/fixtures/data-0.5.1/settings/settings.json"),
            include_str!("../../../tests/fixtures/data-0.5.2/settings/settings.json"),
        ] {
            let stored: Value = serde_json::from_str(stored).unwrap();
            assert!(stored["window"].get("pause_on_focus_loss").is_none());
            let upgraded = super::FORMAT.upgrade(stored).unwrap();
            let settings: super::GameSettings = serde_json::from_value(upgraded).unwrap();
            assert!(settings.window.pause_on_focus_loss);
        }
        // A current stamp, or a development one rerunning the step, keeps the choice.
        let mut document = super::default_value().unwrap();
        document["window"]["pause_on_focus_loss"] = json!(false);
        let upgraded = super::FORMAT.upgrade(document.clone()).unwrap();
        assert_eq!(upgraded["window"]["pause_on_focus_loss"], false);
        // The current format requires the field.
        document["window"]
            .as_object_mut()
            .unwrap()
            .remove("pause_on_focus_loss");
        assert!(serde_json::from_value::<super::GameSettings>(document).is_err());
        // The step refuses a stored file whose window is not an object.
        let mut broken: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/data-0.5.2/settings/settings.json"
        ))
        .unwrap();
        broken["window"] = json!(null);
        assert!(super::FORMAT.upgrade(broken).is_err());
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HudStyle {
    #[default]
    Automatic,
    Classic,
    Modern,
}

impl HudStyle {
    pub fn resolve(self, gr2: bool) -> Self {
        match self {
            Self::Automatic if gr2 => Self::Modern,
            Self::Automatic => Self::Classic,
            style => style,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HudCorner {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Placement of the modern HUD's rows for local drivers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HudPlayerRows {
    /// Consumables under the leaderboard's summary.
    #[default]
    Leaderboard,
    /// Separate cards in a row along the bottom edge.
    Bottom,
    /// Separate cards stacked in the bottom-left corner.
    BottomLeft,
    /// Separate cards stacked in the bottom-right corner.
    BottomRight,
    Off,
}

impl HudPlayerRows {
    /// Separate cards rather than rows inside the leaderboard.
    pub fn cards(self) -> bool {
        matches!(self, Self::Bottom | Self::BottomLeft | Self::BottomRight)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillEstimate {
    Off,
    /// Before the start and on the results.
    #[default]
    PrePost,
    /// Also while driving.
    Always,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HudPositions {
    Lap,
    #[default]
    Checkpoint,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HudGap {
    #[default]
    Off,
    Player,
    Leader,
    Interval,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replay {
    /// Keep every replay when true; otherwise replace the latest autosave.
    pub auto_save: bool,
}
impl Default for Replay {
    fn default() -> Self {
        Self { auto_save: true }
    }
}

/// Persistent presentation preferences; capture is independent of these toggles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ghosts {
    pub qualifying_best: bool,
    pub track_record: bool,
    pub personal_best: bool,
    pub car_best: bool,
    pub personal_car_best: bool,
    pub personal_session_best: bool,
    pub opacity: u8,
}
impl Default for Ghosts {
    fn default() -> Self {
        Self {
            qualifying_best: true,
            track_record: false,
            personal_best: false,
            car_best: false,
            personal_car_best: false,
            personal_session_best: true,
            opacity: 35,
        }
    }
}
impl Ghosts {
    pub fn enabled(self) -> [bool; 6] {
        [
            self.qualifying_best,
            self.track_record,
            self.personal_best,
            self.car_best,
            self.personal_car_best,
            self.personal_session_best,
        ]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameSettings {
    pub schema_version: crate::release::Version,
    pub log_to_file: bool,
    /// Desktop packages check their update feed when the menu opens.
    pub check_for_updates: bool,
    /// Percent of each stick half-axis ignored for local driving controls.
    pub stick_deadzone: u8,
    pub keybinds: crate::keybinds::Keybinds,
    pub window: Window,
    pub graphics: Graphics,
    pub sound: Sound,
    pub camera: Camera,
    pub game: Game,
    pub points: Points,
    pub assets: Assets,
    pub consumables: Consumables,
    pub effects: Effects,
    pub replay: Replay,
    pub ghosts: Ghosts,
}
impl Default for GameSettings {
    fn default() -> Self {
        Self {
            schema_version: FORMAT.stamp(),
            log_to_file: true,
            check_for_updates: true,
            stick_deadzone: 0,
            keybinds: crate::keybinds::Keybinds::default(),
            window: Window::default(),
            graphics: Graphics::default(),
            sound: Sound::default(),
            camera: Camera::default(),
            game: Game::default(),
            points: Points::default(),
            assets: Assets::default(),
            consumables: Consumables::default(),
            effects: Effects::default(),
            replay: Replay::default(),
            ghosts: Ghosts::default(),
        }
    }
}
impl GameSettings {
    pub fn validate(&self) -> Result<()> {
        self.keybinds.validate().context("keybinds")?;
        ensure!(
            self.stick_deadzone <= MAX_STICK_DEADZONE,
            "stick_deadzone must be 0 to {MAX_STICK_DEADZONE} percent"
        );
        ensure!(
            self.game.ai_dynamic_baseline <= 200,
            "game.ai_dynamic_baseline = {}: AI dynamic baseline must be 0..200",
            self.game.ai_dynamic_baseline
        );
        ensure!(
            self.game
                .ai_consistency_override
                .is_none_or(|value| value <= 10),
            "game.ai_consistency_override = {:?}: AI consistency override must be null (use profiles) or 0..10",
            self.game.ai_consistency_override
        );
        ensure!(
            self.game
                .ai_aggression_override
                .is_none_or(|value| (1..=10).contains(&value)),
            "game.ai_aggression_override = {:?}: AI aggression override must be null (use profiles) or 1..10",
            self.game.ai_aggression_override
        );
        ensure!(
            self.game.ai_skill_randomisation <= 20,
            "game.ai_skill_randomisation = {}: AI skill randomisation must be 0..20",
            self.game.ai_skill_randomisation
        );
        ensure!(
            self.schema_version == FORMAT.stamp(),
            "schema_version = {}: Unsupported settings schema version; expected {}",
            self.schema_version,
            FORMAT.stamp()
        );
        for (index, value) in self.window.resolution.into_iter().enumerate() {
            ensure!(
                (320..=7680).contains(&value),
                "window.resolution[{index}] = {value}: Resolution must be within 320..7680 pixels per dimension"
            );
        }
        ensure!(
            self.graphics.render_fps == 0 || (10..=360).contains(&self.graphics.render_fps),
            "graphics.render_fps = {}: Render FPS must be 0 (unlimited) or 10..360",
            self.graphics.render_fps
        );
        ensure!(
            [512, 1024, 2048, 4096].contains(&self.graphics.shadow_map_size),
            "graphics.shadow_map_size = {}: Shadow map size must be 512, 1024, 2048 or 4096",
            self.graphics.shadow_map_size
        );
        ensure!(
            [1, 2, 4, 8, 16].contains(&self.graphics.anisotropy),
            "graphics.anisotropy = {}: Anisotropy must be 1, 2, 4, 8 or 16",
            self.graphics.anisotropy
        );
        ensure!(
            SCENE_RESOLUTIONS.contains(&self.graphics.scene_resolution),
            "graphics.scene_resolution = {}: 3D resolution must be 0 (native), 480, 540, 720, 900, 1080 or 1440",
            self.graphics.scene_resolution
        );
        for (name, volume) in [
            ("volume", self.sound.volume),
            ("engine_volume", self.sound.engine_volume),
            ("ai_volume", self.sound.ai_volume),
            ("skid_volume", self.sound.skid_volume),
            ("effects_volume", self.sound.effects_volume),
            ("rain_volume", self.sound.rain_volume),
            ("ambience_volume", self.sound.ambience_volume),
            ("passby_volume", self.sound.passby_volume),
        ] {
            ensure!(
                volume <= 100,
                "sound.{name} = {volume}: sound volume must be 0..100"
            );
        }
        ensure!(
            self.sound.stereo_width <= 100,
            "sound.stereo_width = {}: stereo width must be 0..100",
            self.sound.stereo_width
        );
        ensure!(
            (25..=200).contains(&self.sound.distance_falloff),
            "sound.distance_falloff = {}: distance falloff must be 25..200",
            self.sound.distance_falloff
        );
        ensure!(
            self.sound.doppler <= 100,
            "sound.doppler = {}: Doppler effect must be 0..100",
            self.sound.doppler
        );
        ensure!(
            self.sound
                .pack
                .as_ref()
                .is_none_or(|p| !p.as_os_str().is_empty()),
            "sound.pack: Sound pack path must be nonempty or null for the default pack"
        );
        ensure!(
            self.graphics
                .palette
                .as_ref()
                .is_none_or(|p| !p.as_os_str().is_empty()),
            "graphics.palette: Palette path must be nonempty or null for the default palette"
        );
        ensure!(
            self.ghosts.opacity <= 100,
            "ghosts.opacity = {}: Ghost opacity must be 0..100",
            self.ghosts.opacity
        );
        for (name, value, min, max) in [
            ("default_preset", self.camera.default_preset, 1, 9),
            ("view_height", self.camera.view_height, 6, 200),
            ("tilt", self.camera.tilt, 15, 90),
            ("rotation", self.camera.rotation, 0, 359),
        ] {
            ensure!(
                (min..=max).contains(&value),
                "camera.{name} = {value}: expected {min}..{max}"
            );
        }
        for (name, value, max) in [
            ("race_laps", self.game.race_laps, 999),
            ("race_minutes", self.game.race_minutes, 999),
            ("race_kilometers", self.game.race_kilometers, 999),
            ("start_index", self.game.start_index, 7),
        ] {
            ensure!(value <= max, "game.{name} = {value}: expected 0..{max}");
        }
        self.points.validate().context("points")?;
        self.consumables.validate().context("consumables")?;
        self.game.qualifying.validate().context("game.qualifying")?;
        self.game.rally.validate().context("game.rally")?;
        self.game.lighting.validate().context("game.lighting")?;
        self.game.weather.validate().context("game.weather")?;
        self.effects
            .dust
            .validate()
            .context("effects.dust.amount")?;
        self.effects
            .smoke
            .validate()
            .context("effects.smoke.amount")?;
        self.effects
            .water
            .validate()
            .context("effects.water.amount")?;
        ensure!(
            self.effects.particle_size <= 200,
            "effects.particle_size = {}: Classic particle size must be 0..200 percent",
            self.effects.particle_size
        );
        ensure!(
            self.effects.hud_car_limit == 0 || (4..=24).contains(&self.effects.hud_car_limit),
            "effects.hud_car_limit = {}: HUD car limit must be 0 or 4..24 (0 shows all cars)",
            self.effects.hud_car_limit
        );
        ensure!(
            (80..=200).contains(&self.effects.hud_scale)
                && self.effects.hud_scale.is_multiple_of(10),
            "effects.hud_scale = {}: HUD scale must be 80..200 percent in steps of 10",
            self.effects.hud_scale
        );
        ensure!(
            (80..=200).contains(&self.effects.car_hud_scale)
                && self.effects.car_hud_scale.is_multiple_of(10),
            "effects.car_hud_scale = {}: Car HUD scale must be 80..200 percent in steps of 10",
            self.effects.car_hud_scale
        );
        Ok(())
    }
}

/// Add or edit only the step for the release under development.
/// Keep the tracked seed current.
pub const FORMAT: crate::data_migration::Format = crate::data_migration::Format {
    name: "settings",
    field: "schema_version",
    steps: &[
        (crate::release::Release::new(0, 5, 1), add_0_5_1_effects),
        (crate::release::Release::new(0, 5, 2), upgrade_0_5_2),
        (crate::release::Release::new(0, 6, 0), upgrade_0_6_0),
        (crate::release::Release::new(0, 6, 3), upgrade_0_6_3),
        (crate::release::Release::new(0, 6, 4), upgrade_0_6_4),
        (crate::release::Release::new(0, 6, 5), upgrade_0_6_5),
        (crate::release::Release::new(1, 0, 1), |document| {
            document.entry("stick_deadzone").or_insert(0.into());
            let camera = document
                .get_mut("camera")
                .and_then(Value::as_object_mut)
                .context("Settings camera must be an object")?;
            camera.entry("match_track_camera").or_insert(true.into());
            camera.entry("remember_adjustments").or_insert(true.into());
            Ok(())
        }),
    ],
};

/// The 3D resolutions Graphics offers: 0 renders at the display's resolution,
/// the others cap the scene's shorter edge.
pub const SCENE_RESOLUTIONS: [u32; 7] = [0, 480, 540, 720, 900, 1080, 1440];

/// The 3D resolution Android chose before it was a setting: 720 lines hold
/// 60 FPS on high-DPI phone GPUs.
pub const ANDROID_SCENE_RESOLUTION: u32 = 720;

pub const MAX_STICK_DEADZONE: u8 = 50;

#[test]
fn stick_deadzone_accepts_up_to_half_travel() {
    let mut settings = GameSettings {
        stick_deadzone: MAX_STICK_DEADZONE,
        ..GameSettings::default()
    };
    settings.validate().unwrap();
    settings.stick_deadzone += 1;
    assert!(settings.validate().is_err());
}

fn upgrade_0_6_5(document: &mut serde_json::Map<String, Value>) -> Result<()> {
    document
        .get_mut("graphics")
        .and_then(Value::as_object_mut)
        .context("Settings graphics must be an object")?
        .entry("skybox")
        .or_insert("classic".into());
    Ok(())
}

/// Existing players start with Classic. Repeated upgrades keep edits except
/// for the withdrawn Illuminated spray option. Edit setup defaults to E
/// in the lobby and has no default controller binding.
fn upgrade_0_6_4(document: &mut serde_json::Map<String, Value>) -> Result<()> {
    let keybinds = document
        .get_mut("keybinds")
        .and_then(Value::as_object_mut)
        .context("Settings keybinds must be an object")?;
    if let Some(controllers) = keybinds.get_mut("controllers") {
        for profile in controllers
            .as_object_mut()
            .context("Controller keybinds must be an object")?
            .values_mut()
        {
            profile
                .as_object_mut()
                .context("Controller keybinds must be objects")?
                .entry("lobby_edit")
                .or_insert_with(|| serde_json::json!([]));
        }
    }
    keybinds
        .entry("lobby_edit")
        .or_insert_with(|| serde_json::json!(["KeyE"]));
    let looks = document
        .get_mut("graphics")
        .and_then(Value::as_object_mut)
        .context("Settings graphics must be an object")?
        .entry("looks")
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .context("Graphics looks must be an object")?;
    looks.remove("spray");
    for (name, value) in serde_json::to_value(VisualEffects::default())?
        .as_object()
        .unwrap()
    {
        looks.entry(name.clone()).or_insert_with(|| value.clone());
    }
    Ok(())
}

/// Keep the old scene resolution on each platform. Only the previous
/// default wave time of 2.1 s becomes Auto. Convert the driver form switch
/// to Results or Off.
fn upgrade_0_6_3(document: &mut serde_json::Map<String, Value>) -> Result<()> {
    add_scene_resolution(document, cfg!(target_os = "android"))?;
    // A development build reruns this step and keeps 2.1 s chosen there.
    let written = crate::data_migration::stamp(
        "settings",
        document
            .get("schema_version")
            .context("Missing settings schema_version")?,
    )?;
    let game = document
        .get_mut("game")
        .and_then(Value::as_object_mut)
        .context("Settings game must be an object")?;
    if written.release < crate::release::Release::new(0, 6, 3)
        && game.get("extended_grid_wave_time").and_then(Value::as_f64) == Some(2.1)
    {
        game.insert("extended_grid_wave_time".into(), "auto".into());
    }
    crate::data_migration::driver_form_choice(game);
    Ok(())
}

fn add_scene_resolution(
    document: &mut serde_json::Map<String, Value>,
    android: bool,
) -> Result<()> {
    document
        .get_mut("graphics")
        .and_then(Value::as_object_mut)
        .context("Settings graphics must be an object")?
        .entry("scene_resolution")
        .or_insert(if android { ANDROID_SCENE_RESOLUTION } else { 0 }.into());
    Ok(())
}

/// Preserve pause on focus loss and copy the saved shadow mode for cars.
/// Keep driver form, AI skill displays, terminal damage and blue flags off.
/// Use default trackside and pass-by volumes.
fn upgrade_0_6_0(document: &mut serde_json::Map<String, Value>) -> Result<()> {
    let graphics = document
        .get_mut("graphics")
        .and_then(Value::as_object_mut)
        .context("Settings graphics must be an object")?;
    // Without a shadow mode, validation reports the missing field.
    if let Some(shadows) = graphics.get("shadow_mode").cloned() {
        graphics.entry("car_shadow_mode").or_insert(shadows);
    }
    for (section, field, value) in [
        ("window", "pause_on_focus_loss", Value::Bool(true)),
        ("game", "driver_form", Value::Bool(false)),
        ("effects", "show_ai_skills", Value::Bool(false)),
        ("sound", "ambience_volume", 70.into()),
        ("sound", "passby_volume", 100.into()),
        ("consumables", "terminal_damage", Value::Bool(false)),
        ("game", "blue_flags", Value::Bool(false)),
    ] {
        document
            .get_mut(section)
            .and_then(Value::as_object_mut)
            .with_context(|| format!("Settings {section} must be an object"))?
            .entry(field)
            .or_insert(value);
    }
    Ok(())
}

/// Add the missed-checkpoint rule, keep boundary walls visible and
/// return automatically selected DirectX 12 to Auto.
fn upgrade_0_5_2(document: &mut serde_json::Map<String, Value>) -> Result<()> {
    missed_checkpoint_rule(document)?;
    // Earlier releases saved DX12 automatically for every NVIDIA adapter, so a
    // saved DX12 is almost never a choice; it measured up to four times slower.
    // A development build reruns this step and keeps DX12 chosen there.
    let written = crate::data_migration::stamp(
        "settings",
        document
            .get("schema_version")
            .context("Missing settings schema_version")?,
    )?;
    let graphics = document
        .get_mut("graphics")
        .and_then(Value::as_object_mut)
        .context("Settings graphics must be an object")?;
    graphics.entry("boundary_wall").or_insert(Value::Bool(true));
    if written.release < crate::release::Release::new(0, 5, 2)
        && graphics.get("windows_backend") == Some(&Value::from("dx12"))
    {
        graphics.insert("windows_backend".into(), "auto".into());
    }
    Ok(())
}

/// Checkpoint feedback becomes the missed-checkpoint rule: on is Warn, off
/// stays Off.
fn missed_checkpoint_rule(document: &mut serde_json::Map<String, Value>) -> Result<()> {
    let game = document
        .get_mut("game")
        .and_then(Value::as_object_mut)
        .context("Settings game must be an object")?;
    if let Some(feedback) = game.remove("checkpoint_feedback") {
        let warn = feedback
            .as_bool()
            .context("Settings game.checkpoint_feedback must be a boolean")?;
        game.entry("missed_checkpoints")
            .or_insert(if warn { "warn" } else { "off" }.into());
    }
    Ok(())
}

/// Show the pit meter by default and keep player rows in the leaderboard.
fn add_0_5_1_effects(document: &mut serde_json::Map<String, Value>) -> Result<()> {
    let effects = document
        .get_mut("effects")
        .and_then(Value::as_object_mut)
        .context("Settings effects must be an object")?;
    effects.entry("pit_meter").or_insert(Value::Bool(true));
    effects
        .entry("hud_player_rows")
        .or_insert("leaderboard".into());
    Ok(())
}

/// Tracked distribution defaults, also embedded for first-launch initialization.
pub const DEFAULT_JSON: &str = include_str!("../../../settings/default-settings.json");

/// The tracked defaults with this build's stamp.
pub fn default_value() -> Result<Value> {
    let mut value: Value =
        serde_json::from_str(DEFAULT_JSON).context("Invalid bundled default settings")?;
    FORMAT.seed(&mut value)?;
    Ok(value)
}

/// The tracked defaults as this build writes them into a new data folder.
pub fn default_bytes() -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(&defaults()?)?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub fn defaults() -> Result<GameSettings> {
    let settings: GameSettings =
        serde_json::from_value(default_value()?).context("Invalid bundled default settings")?;
    settings
        .validate()
        .context("Invalid bundled default settings")?;
    Ok(settings)
}

pub fn read(path: &Path) -> Result<GameSettings> {
    let path = std::path::absolute(path)?;
    let bytes = read_bounded(&path, 65536)
        .with_context(|| format!("Read game settings in {}", path.display()))?;
    let invalid = || format!("Invalid game settings in {}", path.display());
    let document: serde_json::Value = serde_json::from_slice(&bytes).with_context(invalid)?;
    let upgraded = if FORMAT.upgrades(FORMAT.version(&document).with_context(invalid)?) {
        Some(FORMAT.upgrade(document.clone()).with_context(invalid)?)
    } else {
        None
    };
    let settings: GameSettings = match upgraded.filter(|upgraded| *upgraded != document) {
        Some(upgraded) => serde_path_to_error::deserialize(upgraded).with_context(invalid)?,
        // Decode files the upgrade leaves as they are, including current ones a
        // development build re-steps, from their bytes so errors keep line and
        // column.
        None => {
            let mut deserializer = serde_json::Deserializer::from_slice(&bytes);
            let settings =
                serde_path_to_error::deserialize(&mut deserializer).with_context(invalid)?;
            deserializer.end().with_context(invalid)?;
            settings
        }
    };
    settings
        .validate()
        .with_context(|| format!("Invalid game settings in {}", path.display()))?;
    Ok(settings)
}

static NEXT: AtomicU64 = AtomicU64::new(0);
static EDIT_LOCK: Mutex<()> = Mutex::new(());

/// Merge edited fields into the latest settings and save them atomically.
pub fn save_fields(path: &Path, edits: &[(&str, serde_json::Value)]) -> Result<GameSettings> {
    // Background window, Options and race-menu saves must merge serially.
    let _guard = EDIT_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut document = serde_json::to_value(read(path)?)?;
    for (pointer, value) in edits {
        *document
            .pointer_mut(pointer)
            .with_context(|| format!("Unknown settings field {pointer}"))? = value.clone();
    }
    let updated: GameSettings = serde_json::from_value(document)?;
    save(path, &updated)?;
    Ok(updated)
}

fn publish(path: &Path, settings: &GameSettings, create: bool) -> Result<()> {
    settings.validate()?;
    publish_document(path, settings, create)
}

pub(crate) fn publish_json(path: &Path, value: &impl Serialize) -> Result<()> {
    publish_document(path, value, !path.exists())
}

fn publish_document(path: &Path, settings: &impl Serialize, create: bool) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if create {
        fs::create_dir_all(parent)?;
    }
    let permissions = if create {
        None
    } else {
        let permissions = fs::metadata(path)
            .with_context(|| format!("Read permissions of {}", path.display()))?
            .permissions();
        ensure!(!permissions.readonly(), "Settings file is read-only");
        Some(permissions)
    };
    let (temp, mut file) = loop {
        let temp = parent.join(format!(
            ".game-settings-{}-{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
        {
            Ok(file) => break (temp, file),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).with_context(|| format!("Create {}", temp.display())),
        }
    };
    let result = (|| -> Result<()> {
        file.write_all(&serde_json::to_vec_pretty(settings)?)
            .with_context(|| format!("Write {}", temp.display()))?;
        file.write_all(b"\n")
            .with_context(|| format!("Write newline to {}", temp.display()))?;
        file.sync_all()
            .with_context(|| format!("Flush {}", temp.display()))?;
        drop(file);
        if let Some(permissions) = permissions {
            fs::set_permissions(&temp, permissions)
                .with_context(|| format!("Set permissions of {}", temp.display()))?;
        }
        if create {
            match crate::file_publish::create(&temp, path) {
                Ok(()) => (),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(e) => return Err(e).with_context(|| format!("Publish {}", path.display())),
            }
        } else {
            crate::file_publish::retry(|| fs::rename(&temp, path))
                .with_context(|| format!("Replace {} with {}", path.display(), temp.display()))?;
        }
        Ok(())
    })();
    // Publication moved or linked the stage; drop any leftover. `result`
    // carries the error.
    let _ = fs::remove_file(&temp);
    result
}
/// Create the unified settings file with defaults on first use.
pub fn load(path: &Path, create: bool) -> Result<GameSettings> {
    if create && !path.exists() {
        publish(path, &defaults()?, true)?;
    }
    read(path)
}
pub fn save(path: &Path, settings: &GameSettings) -> Result<()> {
    publish(
        &path
            .canonicalize()
            .with_context(|| format!("Resolve settings path {}", path.display()))?,
        settings,
        false,
    )
}
pub fn source(path: &Path, values: Consumables) -> Result<serde_json::Value> {
    let path = path.canonicalize()?;
    Ok(
        serde_json::json!({"path":crate::assets::display_path(&path), "sha256":sha256(&read_bounded(&path, 65536)?), "values":values}),
    )
}

pub fn relative(path: &Path, base: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    }
}
