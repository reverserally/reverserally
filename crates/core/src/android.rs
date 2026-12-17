//! Fixed offline race using the same owned 100 Hz session as the desktop game.
pub mod assets;
#[cfg(target_os = "android")]
pub mod documents;
mod navigation;
use crate::Args;
use anyhow::Result;
use bevy::prelude::*;
pub use navigation::configure as configure_navigation;
use reverserally_engine::settings;
use {
    anyhow::Context,
    clap::{CommandFactory, FromArgMatches, Parser},
    serde_json::json,
    std::{
        fs,
        io::Write,
        path::{Path, PathBuf},
    },
};

pub fn usable_rect(window: &Window) -> Rect {
    let full = Rect::from_corners(Vec2::ZERO, Vec2::new(window.width(), window.height()));
    #[cfg(target_os = "android")]
    if let Some(app) = bevy::android::ANDROID_APP.get() {
        let rect = app.content_rect();
        return content_rect(
            full,
            window.scale_factor(),
            [rect.left, rect.top, rect.right, rect.bottom],
        );
    }
    full
}

pub fn content_rect(full: Rect, scale: f32, rect: [i32; 4]) -> Rect {
    if !scale.is_finite() || scale <= 0. || rect[2] <= rect[0] || rect[3] <= rect[1] {
        return full;
    }
    let inset = Rect::from_corners(
        Vec2::new(rect[0] as f32, rect[1] as f32) / scale,
        Vec2::new(rect[2] as f32, rect[3] as f32) / scale,
    )
    .intersect(full);
    if inset.width() > 0. && inset.height() > 0. {
        inset
    } else {
        full
    }
}

pub const CAR: &str = reverserally_engine::android_bundle::DEFAULT_CAR;
pub const TRACK: &str = reverserally_engine::android_bundle::DEFAULT_TRACK;

pub fn configuration(data: PathBuf) -> Result<Args> {
    let mut args = Args::try_parse_from(["reverserally-android", "--android-spike", "--no-menu"])?;
    let assets = data.join("assets");
    args.track = Some(assets.join(TRACK));
    args.roster = Some(data.join("demo-roster.json"));
    args.settings_file = Some(data.join("demo-settings.json"));
    args.palette = Some(assets.join("palettes/RR/ReverseRally.pal"));
    args.sounds_dir = assets.join("sounds/RR");
    args.asset_root = Some(assets);
    args.data_dir = Some(data);
    args.laps = Some(3);
    args.seed = Some(0);
    args.camera = Some(crate::CameraMode::Follow);
    args.preferences.camera.mode = crate::CameraMode::Follow;
    args.render_fps = 120;
    args.vsync = true;
    args.shadow_mode = crate::graphics::ShadowMode::Simple;
    args.car_shadow_mode = crate::graphics::ShadowMode::Simple;
    args.anisotropy = 1;
    args.preferences.graphics.shadow_mode = args.shadow_mode;
    args.preferences.graphics.car_shadow_mode = args.car_shadow_mode;
    args.preferences.graphics.anisotropy = args.anisotropy;
    args.preferences.graphics.render_fps = args.render_fps;
    args.preferences.graphics.scene_resolution = settings::ANDROID_SCENE_RESOLUTION;
    args.preferences.graphics.show_fps = settings::FpsDisplay::Graph;
    args.preferences.effects.show_replay_controls = false;
    args.preferences.game.rewind = false;
    args.preferences.game.debug_controls = false;
    args.preferences.game.extended_starting_grid = true;
    args.preferences.game.ai_skill_mode = reverserally_engine::ai_skills::Mode::Fixed;
    Ok(args)
}

/// Publish a complete first-use file without replacing existing or concurrent data.
pub fn seed_file(path: &Path, bytes: &[u8]) -> Result<()> {
    if path.try_exists()? {
        return Ok(());
    }
    let parent = path
        .parent()
        .context("Seed file needs a parent directory")?;
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(
        ".android-seed-{}.tmp",
        reverserally_engine::profiles::new_id()
    ));
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = (|| -> Result<()> {
        output.write_all(bytes)?;
        output.sync_all()?;
        drop(output);
        match reverserally_engine::file_publish::create(&temporary, path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
            Err(error) => Err(error.into()),
        }
    })();
    // Hard-link publication leaves the stage behind; the seed result is returned.
    let _ = fs::remove_file(&temporary);
    result.with_context(|| format!("Seed {}", path.display()))
}

/// Verify a manifest entry before seeding; retain existing extracted files.
pub fn seed_asset(
    data: &Path,
    entry: &reverserally_engine::android_bundle::Entry,
    bytes: &[u8],
) -> Result<()> {
    entry.verify(bytes)?;
    seed_file(&data.join("assets").join(&entry.path), bytes)
}

/// Seed this experiment's setup once; later launches validate and preserve it.
pub fn prepare(data: PathBuf) -> Result<Args> {
    fs::create_dir_all(&data)?;
    let args = configuration(data)?;
    seed_settings(&args)?;
    let roster: Vec<_> = (0..24)
        .map(|i| {
            let mut driver = json!({
                "car": format!("assets/{CAR}"), "car_index": 0,
                "name": if i == 0 { "Player".into() } else { format!("Car {:02}", i + 1) },
                "controller": if i == 0 { "human" } else { "ai" },
                "primary_color": [50 + i * 83 % 206, 50 + i * 137 % 206, 50 + i * 191 % 206],
                "secondary_color": [240, 240, 240]
            });
            if i != 0 {
                driver["skill"] = json!(100);
                driver["pace"] = json!(5);
            } else {
                driver["input_slot"] = json!(0);
            }
            driver
        })
        .collect();
    let path = args.roster.as_ref().unwrap();
    seed_file(path, &serde_json::to_vec(&roster)?)?;
    Ok(args)
}

pub fn seed_settings(args: &Args) -> Result<()> {
    write_settings_seed(args.settings_file.as_ref().unwrap(), &args.preferences)
}

pub fn write_settings_seed(path: &Path, preferences: &settings::GameSettings) -> Result<()> {
    preferences.validate()?;
    seed_file(path, &serde_json::to_vec_pretty(preferences)?)?;
    settings::load(path, false)?;
    Ok(())
}

/// First-use settings for the app: the desktop defaults, with the lighter
/// shadows, filtering, 720-line 3D scene, 60 FPS pacing and Economy GR2 AI
/// planning that hold 60 FPS sustainably on phone hardware. The fixed spike
/// fixture keeps its own scenario settings.
pub fn app_preferences() -> Result<settings::GameSettings> {
    let mut preferences = settings::defaults()?;
    let graphics = &mut preferences.graphics;
    graphics.shadow_mode = crate::graphics::ShadowMode::Simple;
    graphics.car_shadow_mode = crate::graphics::ShadowMode::Simple;
    graphics.anisotropy = 1;
    graphics.render_fps = 60;
    graphics.scene_resolution = settings::ANDROID_SCENE_RESOLUTION;
    preferences.camera.mode = crate::CameraMode::Follow;
    preferences.game.gr2_ai_planning = reverserally_engine::physics::gr2_ai::Planning::Economy;
    Ok(preferences)
}

/// Enter shared menus with a private collection and no desktop launch arguments.
pub fn app_configuration(data: PathBuf) -> Result<Args> {
    let seed = configuration(data.clone())?;
    write_settings_seed(seed.settings_file.as_ref().unwrap(), &app_preferences()?)?;
    let assets = data.join("assets");
    for directory in ["cars", "tracks", "palettes", "sounds"].map(|name| assets.join(name)) {
        fs::create_dir_all(directory)?;
    }
    let mut arguments = vec!["reverserally-android".into(), "--menu".into()];
    for (option, path) in [
        ("--data-dir", data),
        ("--settings", seed.settings_file.unwrap()),
        ("--cars-dir", assets.join("cars")),
        ("--tracks-dir", assets.join("tracks")),
        (
            "--sounds-dir",
            assets
                .join("sounds")
                .join(reverserally_engine::assets::sounds::DEFAULT_PACK),
        ),
    ] {
        arguments.push(std::ffi::OsString::from(option));
        arguments.push(path.into_os_string());
    }
    let matches = Args::command().try_get_matches_from(arguments)?;
    let mut args = Args::from_arg_matches(&matches)?.configured(&matches)?;
    args.android_app = true;
    args.data_location_file = None;
    args.asset_root = Some(assets);
    args.additional_cars_dirs.clear();
    args.additional_tracks_dirs.clear();
    args.additional_sounds_dirs.clear();
    assets::refresh(&mut args)?;
    Ok(args)
}

#[cfg(all(target_os = "android", feature = "ai-profile"))]
fn merge_json(base: &mut serde_json::Value, patch: &serde_json::Value) {
    if let (serde_json::Value::Object(base_map), serde_json::Value::Object(patch_map)) =
        (&mut *base, patch)
    {
        for (key, value) in patch_map {
            merge_json(
                base_map.entry(key).or_insert(serde_json::Value::Null),
                value,
            );
        }
    } else {
        *base = patch.clone();
    }
}

/// Opt-in profiling/benchmark launch from an ADB intent extra. Never compiled
/// into ordinary Android builds (`cfg(feature = "ai-profile")`).
#[cfg(all(target_os = "android", feature = "ai-profile"))]
pub fn profile_configuration(
    data: PathBuf,
    external_dir: Option<PathBuf>,
    spec_or_at_path: &str,
) -> Result<Args> {
    #[derive(serde::Deserialize)]
    struct ProfileLaunch {
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        ai_profile: Option<String>,
        #[serde(default = "default_true")]
        render_profile: bool,
        #[serde(default)]
        settings_override: Option<serde_json::Value>,
    }
    fn default_true() -> bool {
        true
    }
    let output_root = external_dir.unwrap_or_else(|| data.join("benchmarks"));
    fs::create_dir_all(&output_root)?;
    let spec_json = if let Some(rel) = spec_or_at_path.strip_prefix('@') {
        let path = Path::new(rel);
        let full = if path.is_absolute() {
            path.to_path_buf()
        } else {
            output_root.join(path)
        };
        fs::read_to_string(&full)
            .with_context(|| format!("Read Android profile launch spec {}", full.display()))?
    } else {
        spec_or_at_path.to_owned()
    };
    let spec: ProfileLaunch =
        serde_json::from_str(&spec_json).context("Parse Android profile launch JSON")?;
    let mut preferences = app_preferences()?;
    if let Some(patch) = &spec.settings_override {
        let mut value = serde_json::to_value(&preferences)?;
        merge_json(&mut value, patch);
        preferences = serde_json::from_value(value).context("Apply settings_override")?;
    }
    preferences.validate()?;
    let settings_path = data.join(".profile-settings.json");
    fs::write(&settings_path, serde_json::to_vec_pretty(&preferences)?)
        .with_context(|| format!("Write {}", settings_path.display()))?;
    if let Some(ai_profile) = spec.ai_profile {
        let path = Path::new(&ai_profile);
        let full = if path.is_absolute() {
            path.to_path_buf()
        } else {
            output_root.join(path)
        };
        reverserally_engine::ai_profile::configure(full, spec.render_profile);
    }
    let assets = data.join("assets");
    for directory in ["cars", "tracks", "palettes", "sounds"].map(|name| assets.join(name)) {
        fs::create_dir_all(directory)?;
    }
    let mut arguments: Vec<std::ffi::OsString> = vec!["reverserally-android".into()];
    if spec.args.is_empty() {
        arguments.push("--menu".into());
    }
    for (option, path) in [
        ("--data-dir", data),
        ("--settings", settings_path),
        ("--cars-dir", assets.join("cars")),
        ("--tracks-dir", assets.join("tracks")),
        (
            "--sounds-dir",
            assets
                .join("sounds")
                .join(reverserally_engine::assets::sounds::DEFAULT_PACK),
        ),
    ] {
        arguments.push(std::ffi::OsString::from(option));
        arguments.push(path.into_os_string());
    }
    let mut i = 0;
    while i < spec.args.len() {
        let flag = &spec.args[i];
        arguments.push(std::ffi::OsString::from(flag));
        let resolve_base = match flag.as_str() {
            "--track" | "--car" | "--palette" => Some(&assets),
            "--benchmark-report" => Some(&output_root),
            _ => None,
        };
        if let Some(base) = resolve_base
            && i + 1 < spec.args.len()
        {
            i += 1;
            let value = Path::new(&spec.args[i]);
            let full = if value.is_absolute() {
                value.to_path_buf()
            } else {
                base.join(value)
            };
            arguments.push(full.into_os_string());
        }
        i += 1;
    }
    let matches = Args::command().try_get_matches_from(arguments)?;
    let mut args = Args::from_arg_matches(&matches)?.configured(&matches)?;
    args.android_app = true;
    args.data_location_file = None;
    args.asset_root = Some(assets);
    args.additional_cars_dirs.clear();
    args.additional_tracks_dirs.clear();
    args.additional_sounds_dirs.clear();
    assets::refresh(&mut args)?;
    Ok(args)
}

#[cfg(any(test, feature = "test-support"))]
pub mod test_fixture {
    use super::*;

    pub fn fixture_entry(name: &str) -> reverserally_engine::android_bundle::Entry {
        let path = std::path::PathBuf::from(env!("GAME_ROOT"))
            .join("assets")
            .join(name);
        reverserally_engine::android_bundle::Entry::new(name.to_owned(), &fs::read(path).unwrap())
            .unwrap()
    }

    pub struct Fixture(pub PathBuf);
    impl Fixture {
        #[expect(clippy::new_without_default, reason = "test fixture")]
        pub fn new() -> Self {
            let fixture = Self::empty();
            for name in [
                CAR,
                TRACK,
                "palettes/RR/ReverseRally.pal",
                "sounds/RR/engine.wav",
                "sounds/RR/skid.wav",
                "sounds/RR/damage.wav",
                "sounds/RR/ding.wav",
                "sounds/RR/yeah.wav",
            ] {
                let source = std::path::PathBuf::from(env!("GAME_ROOT"))
                    .join("assets")
                    .join(name);
                seed_asset(&fixture.0, &fixture_entry(name), &fs::read(source).unwrap()).unwrap();
            }
            fixture
        }
        pub fn empty() -> Self {
            let data = std::env::temp_dir().join(reverserally_engine::profiles::new_id());
            fs::create_dir_all(data.join("assets")).unwrap();
            Self(data)
        }
        pub fn simulation(&self) -> crate::simulation::Simulation {
            let args = prepare(self.0.clone()).unwrap();
            let mut result = None;
            crate::run_session_with(args, |sim, _| {
                result = Some(sim);
                Ok(())
            })
            .unwrap();
            result.unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}
#[cfg(any(test, feature = "test-support"))]
pub use test_fixture as tests;
