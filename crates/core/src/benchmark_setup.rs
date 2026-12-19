//! Portable launch recipe, independent of report measurements and build identity.
use crate::Args;
use anyhow::{Context, Result, ensure};
use reverserally_engine::settings;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const REPORT_SCHEMA: u32 = 3;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    pub settings: settings::GameSettings,
    pub no_scenery: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub atmosphere: Option<crate::graphics::Atmosphere>,
    pub track: PathBuf,
    pub car: PathBuf,
    pub car_index: u32,
    pub primary_color: Option<[u8; 3]>,
    pub secondary_color: Option<[u8; 3]>,
    pub palette: PathBuf,
    pub sound_directories: Vec<PathBuf>,
    pub asset_root: Option<PathBuf>,
    pub cars: u8,
    pub human: bool,
    pub seconds: u32,
    pub warmup_seconds: u32,
    pub skill: u8,
    pub uncapped: bool,
}

impl Setup {
    pub fn read(path: &Path) -> Result<Self> {
        use std::io::Read;
        #[derive(Deserialize)]
        struct Recipe {
            schema: u32,
            setup: Setup,
        }
        // Skip diagnostic geometry rather than materializing a complete report.
        // The file cap still bounds parsing work, including ignored fields.
        const LIMIT: u64 = 64 * 1024 * 1024;
        let file = std::fs::File::open(path)?;
        ensure!(
            file.metadata()?.len() <= LIMIT,
            "Benchmark report exceeds 64 MiB"
        );
        let report: Recipe = serde_json::from_reader(std::io::BufReader::new(file.take(LIMIT + 1)))
            .context("Invalid benchmark JSON or setup")?;
        ensure!(
            report.schema == REPORT_SCHEMA,
            "Unsupported benchmark report schema; regenerate the report with this build"
        );
        let setup = report.setup;
        setup.settings.validate()?;
        ensure!(
            (1..=24).contains(&setup.cars),
            "Benchmark requires 1 to 24 cars"
        );
        ensure!(
            (1..=600).contains(&setup.seconds),
            "Invalid benchmark duration"
        );
        ensure!(
            (1..=120).contains(&setup.warmup_seconds),
            "Invalid benchmark warm-up"
        );
        ensure!(setup.skill <= 200, "Invalid benchmark skill");
        ensure!(
            !setup.sound_directories.is_empty() && setup.sound_directories.len() <= 16,
            "Invalid benchmark sound directories"
        );
        ensure!(
            [&setup.track, &setup.car, &setup.palette]
                .into_iter()
                .chain(setup.sound_directories.iter())
                .chain(setup.asset_root.iter())
                .all(|p| p.is_absolute()),
            "Benchmark asset paths must be absolute; override relocated assets on the CLI"
        );
        Ok(setup)
    }

    pub fn capture(args: &Args, launch: &reverserally_engine::session::Launch) -> Result<Self> {
        let absolute = |p: &Path| -> Result<PathBuf> { Ok(std::path::absolute(p)?) };
        let mut settings = args.preferences.clone();
        let graphics = args.graphics_settings();
        settings.graphics.terrain_filter = graphics.terrain_filter;
        settings.graphics.terrain_reconstruction = graphics.terrain_reconstruction;
        settings.graphics.outside_world = graphics.outside_world;
        settings.graphics.car_shading = graphics.car_shading;
        settings.graphics.hd_cars = graphics.hd_cars;
        settings.graphics.default_wheel_style = graphics.default_wheel_style;
        settings.graphics.default_sd_head = graphics.default_sd_head;
        settings.graphics.hd_car_textures = graphics.hd_car_textures;
        settings.graphics.real_spheres = graphics.real_spheres;
        settings.graphics.shadow_mode = graphics.shadow_mode;
        settings.graphics.car_shadow_mode = graphics.car_shadow_mode;
        settings.graphics.antialiasing = graphics.antialiasing;
        // Store the Full preference, not Off/Simple's inactive 1-pixel allocation.
        settings.graphics.shadow_map_size = args.shadow_map_size;
        settings.graphics.anisotropy = graphics.anisotropy;
        settings.graphics.render_fps = args.render_fps;
        settings.graphics.vsync = args.vsync;
        settings.window.resolution = [args.window_size[0], args.window_size[1]];
        settings.sound.volume = args.sound_volume;
        settings.camera.mode = args.camera_mode();
        settings.camera.view_height = args.view_height;
        settings.camera.match_track_camera = args.match_track_camera;
        settings.camera.tilt = args.camera_tilt;
        settings.camera.rotation = args.camera_rotation;
        settings.camera.dynamic_zoom = args.dynamic_zoom;
        settings.camera.dynamic_pan = args.dynamic_pan;
        settings.game.reverse_track = args.reverse_track;
        let physics = &launch.metadata;
        settings.game.seed = physics.seed;
        settings.consumables = physics.settings;
        settings.game.recovery = physics.launch_options.recovery;
        let driver = physics.roster.first().context("Missing benchmark driver")?;
        let visual = launch.visual(&driver.id)?;
        Ok(Self {
            settings,
            no_scenery: args.no_scenery,
            atmosphere: args.atmosphere,
            track: args.track.clone().context("Missing benchmark track")?,
            car: driver.car.as_str().into(),
            car_index: driver.car_index as u32,
            primary_color: Some(visual.primary_color),
            secondary_color: Some(visual.secondary_color),
            palette: launch.track.palette_source.clone().into(),
            sound_directories: args
                .sound_directories()
                .iter()
                .map(|p| absolute(p))
                .collect::<Result<_>>()?,
            asset_root: args.asset_root.as_deref().map(absolute).transpose()?,
            cars: args.benchmark.context("Missing benchmark count")?,
            human: args.benchmark_human,
            seconds: args.benchmark_seconds,
            warmup_seconds: args.benchmark_warmup,
            skill: args.benchmark_skill,
            uncapped: args.benchmark_uncapped,
        })
    }

    pub fn restore(&self, args: &mut Args, explicit: impl Fn(&str) -> bool) {
        if !explicit("atmosphere") {
            args.atmosphere = self.atmosphere;
        }
        if !explicit("no_scenery") && !explicit("scenery") {
            args.no_scenery = self.no_scenery;
        }
        if !explicit("benchmark") {
            args.benchmark = Some(self.cars);
        }
        if !explicit("benchmark_seconds") {
            args.benchmark_seconds = self.seconds;
        }
        if !explicit("benchmark_warmup") {
            args.benchmark_warmup = self.warmup_seconds;
        }
        if !explicit("benchmark_skill") {
            args.benchmark_skill = self.skill;
        }
        if !explicit("benchmark_human") {
            args.benchmark_human = self.human;
        }
        if !explicit("benchmark_uncapped") {
            args.benchmark_uncapped = self.uncapped;
        }
        if args.benchmark_capped {
            args.benchmark_uncapped = false;
        }
        if !explicit("track") {
            args.track = Some(self.track.clone());
        }
        if !explicit("car") {
            args.car = Some(self.car.clone());
            if !explicit("car_index") && !explicit("car_name") {
                args.car_index = Some(self.car_index);
            }
        }
        if !explicit("primary_color") {
            args.primary_color = self.primary_color;
        }
        if !explicit("secondary_color") {
            args.secondary_color = self.secondary_color;
        }
        if !explicit("palette") {
            args.palette = Some(self.palette.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn captured_terrain_settings_preserve_cli_overrides() {
        let root = std::path::absolute("benchmark-capture-fixture").unwrap();
        for reconstruction in [false, true] {
            let mut args = Args::try_parse_from([
                "game",
                "--terrain-filter",
                "textured",
                if reconstruction {
                    "--terrain-reconstruction=true"
                } else {
                    "--terrain-reconstruction=false"
                },
            ])
            .unwrap();
            args.preferences.graphics.terrain_filter = crate::graphics::TerrainFilter::Smooth;
            args.preferences.graphics.terrain_reconstruction = !reconstruction;
            args.track = Some(root.join("track.trk"));
            args.benchmark = Some(1);
            let roster = vec![reverserally_engine::session::Driver {
                id: "Player".into(),
                car: root.join("cars.car").to_string_lossy().into_owned(),
                car_index: 0,
                pace: 5,
                ..Default::default()
            }];
            let launch = reverserally_engine::session::Launch {
                metadata: reverserally_engine::session::Metadata {
                    physics: reverserally_engine::release::stamp(
                        reverserally_engine::session::PHYSICS,
                    ),
                    race_rules: reverserally_engine::release::stamp(
                        reverserally_engine::session::RACE_RULES,
                    ),
                    reference_model: String::new(),
                    vehicle_controls: String::new(),
                    protocol: 0,
                    state_schema: String::new(),
                    state_fields: Vec::new(),
                    ai_skill_assignment: reverserally_engine::ai_skills::Assignment::new(
                        &roster,
                        &Default::default(),
                        0,
                    )
                    .unwrap(),
                    roster,
                    participant_ids: vec!["Player".into()],
                    car_name: String::new(),
                    settings: args.preferences.consumables,
                    settings_source: serde_json::Value::Null,
                    source: Default::default(),
                    launch_options: Default::default(),
                    seed: 0,
                    source_tick: 0,
                    world_size: 0,
                    cadence: String::new(),
                    ai_controller: Default::default(),
                    decision_log: String::new(),
                    initial_fingerprint: None,
                    initial_state_sha256: None,
                    limitations: Vec::new(),
                    hd_models: Default::default(),
                    ai_skill_seed: 0,
                    ai_overrides: Default::default(),
                    lighting: Default::default(),
                    weather: Default::default(),
                    weather_seed: 0,
                    weather_cycle_ticks: 0,
                    weather_race_cycles: 0,
                    scenario: None,
                    scenario_sha256: None,
                    resume_checkpoint: None,
                    checkpoint_sha256: None,
                },
                visuals: [("Player".to_owned(), Default::default())].into(),
                track: reverserally_engine::assets::visual::TrackView {
                    palette_source: root.join("palette.pal").to_string_lossy().into_owned(),
                    ..Default::default()
                },
                controls: None,
            };
            let setup = Setup::capture(&args, &launch).unwrap();
            let saved: Setup =
                serde_json::from_value(serde_json::to_value(setup).unwrap()).unwrap();
            assert_eq!(
                saved.settings.graphics.terrain_filter,
                crate::graphics::TerrainFilter::Textured
            );
            assert_eq!(
                saved.settings.graphics.terrain_reconstruction,
                reconstruction
            );
        }
    }
}
