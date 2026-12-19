//! Render a sequence of fractional replay ticks without a window or live clock.
use anyhow::{Context, Result, ensure};
use bevy::{
    camera::{RenderTarget, ShadowLodOrigin},
    prelude::*,
    render::{
        RenderApp,
        render_resource::{PipelineCache, TextureFormat},
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
};
use clap::Parser;
use reverserally_core::{self as core, Args, free_camera::FreeCamera, simulation::Simulation};
use reverserally_engine::settings;
use reverserally_game::{
    graphics_plugins::GraphicsPlugins, lap_database::cameras::Pose, recording::Reader,
};
use reverserally_render::render::{self, FollowCamera, ViewState};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
};

#[path = "wav.rs"]
pub mod wav;

#[derive(clap::Args)]
pub(super) struct Capture {
    replay: PathBuf,
    plan: PathBuf,
    output: PathBuf,
    /// Game settings file for the graphics and effects pass or the sound mix.
    #[arg(long)]
    settings: Option<PathBuf>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    tick: f64,
    eye: Option<[f32; 3]>,
    target: Option<[f32; 3]>,
    fov: Option<f32>,
}

impl Frame {
    fn seek(&self, sim: &mut Simulation) -> Result<core::bridge::Frame> {
        let upper = self.tick.ceil() as u64;
        let lower = upper.saturating_sub(1);
        // Keep adjacent samples even when a scouting cut jumps across the replay.
        if sim.bridge.tick > upper || sim.bridge.tick + 8 < upper {
            sim.seek_replay(lower)?;
        }
        while sim.bridge.tick < upper {
            sim.seek_replay(sim.bridge.tick + 1)?;
        }
        sim.clock.accumulator = (self.tick - lower as f64) / 100.;
        Ok(sim.current)
    }

    fn verify(
        &self,
        world: &World,
        reference: &mut Reader,
        before: core::bridge::Frame,
    ) -> Result<()> {
        let tick = self.tick.ceil() as u64;
        reference.seek(tick)?;
        let sim = world.non_send::<Simulation>();
        let playback = sim
            .playback
            .as_ref()
            .context("Lost replay during capture")?;
        ensure!(
            sim.current == before
                && playback.reader.tick == tick
                && playback.reader.image == reference.image,
            "Capture diverged from headless playback at tick {tick}"
        );
        Ok(())
    }

    fn camera(&self) -> Result<Pose> {
        let (Some(eye), Some(target), Some(fov)) = (self.eye, self.target, self.fov) else {
            anyhow::bail!(
                "Expected eye, target and fov together at tick {}",
                self.tick
            );
        };
        let delta = Vec3::from(target) - Vec3::from(eye);
        ensure!(
            delta.is_finite() && delta.length_squared() > 0.0001,
            "Invalid sight line"
        );
        let pose = Pose {
            position: eye,
            yaw: (-delta.x).atan2(-delta.z),
            pitch: delta.y.atan2(delta.x.hypot(delta.z)),
            fov: fov.to_radians(),
        };
        pose.validate()?;
        Ok(pose)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shot {
    width: u32,
    height: u32,
    slot: usize,
    dust: Option<f32>,
    #[serde(default)]
    native_dust: bool,
    camera: Option<settings::CameraMode>,
    follow_span: Option<u32>,
    follow_tilt: Option<u32>,
    outside_world: Option<bool>,
    night: Option<bool>,
    wet: Option<bool>,
    water_reflections: Option<bool>,
    ground_mist: Option<bool>,
    dof: Option<bool>,
    tilt_shift: Option<bool>,
    #[serde(default)]
    settings: Overrides,
    frames: Vec<Frame>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Overrides {
    graphics: Map<String, Value>,
    effects: Map<String, Value>,
}

// Patch individual leaves, so setting e.g. looks.bloom preserves the rest of the preset.
fn overlay(target: &mut Value, changes: &Map<String, Value>, path: &str) -> Result<()> {
    for (name, value) in changes {
        let field = target
            .get_mut(name)
            .with_context(|| format!("Unknown shot setting {path}.{name}"))?;
        if let Some(children) = value.as_object() {
            ensure!(field.is_object(), "Unexpected object at {path}.{name}");
            overlay(field, children, &format!("{path}.{name}"))?;
        } else {
            field.clone_from(value);
        }
    }
    Ok(())
}

impl Capture {
    fn load(&self, preset: Option<&Path>, hd: Option<bool>) -> Result<(Shot, Args)> {
        let shot: Shot = serde_json::from_slice(
            &reverserally_game::assets::records::read_bounded(&self.plan, 16 << 20)?,
        )?;
        ensure!(
            (32..=4096).contains(&shot.width) && (32..=4096).contains(&shot.height),
            "Invalid size"
        );
        let mut args = shot.render_args(preset, hd)?;
        args.watch = Some(self.replay.clone());
        // Sibling passes share terrain. Windows verbatim paths reject the terrain runner's slashes.
        let data = std::path::absolute(&self.output)?.with_file_name(".director");
        fs::create_dir_all(&data)?;
        args.data_dir = Some(data);
        Ok((shot, args))
    }
}

impl Shot {
    fn validate_replay(&self, sim: &Simulation) -> Result<()> {
        let ticks = sim.remaining();
        ensure!(self.slot < sim.current.count, "Missing car {}", self.slot);
        for frame in &self.frames {
            ensure!(
                (0.0..=ticks as f64).contains(&frame.tick),
                "Tick {} outside replay ending at {ticks}",
                frame.tick
            );
            ensure!(
                frame.tick.fract() == 0. || frame.tick.ceil() < ticks as f64,
                "Playback holds the final sample. Leave one extra tick for interpolation"
            );
        }
        Ok(())
    }

    fn render_args(&self, preset: Option<&Path>, hd: Option<bool>) -> Result<Args> {
        let mut args = Args::try_parse_from(["game", "--sound-volume", "0"])?;
        let mut config = settings::GameSettings::default();
        let follow = self.camera == Some(settings::CameraMode::Follow);
        ensure!(
            follow || (self.follow_span.is_none() && self.follow_tilt.is_none()),
            "follow_span and follow_tilt require camera = follow"
        );
        ensure!(
            (1..=14400).contains(&self.frames.len()),
            "Invalid frame count"
        );
        for frame in &self.frames {
            // Older follow plans include complete poses. Chase only needs the tick.
            if !follow || frame.eye.is_some() || frame.target.is_some() || frame.fov.is_some() {
                frame.camera()?;
            }
        }
        config.camera.view_height = self.follow_span.unwrap_or(args.view_height);
        config.camera.tilt = self.follow_tilt.unwrap_or(args.camera_tilt);
        if let Some(path) = preset {
            let file = settings::read(path)?;
            config.graphics = file.graphics;
            config.effects = file.effects;
        } else {
            config.graphics.antialiasing = settings::Antialiasing::Msaa4;
            config.graphics.terrain_filter = settings::TerrainFilter::Smooth;
            config.graphics.terrain_reconstruction = true;
            config.graphics.outside_world = true;
        }

        // Legacy shot flags override only the fields they actually specify.
        let g = &mut config.graphics;
        g.outside_world = self.outside_world.unwrap_or(g.outside_world);
        let looks = &mut g.looks;
        looks.headlight_beams = self.night.unwrap_or(looks.headlight_beams);
        looks.water_reflections =
            self.wet == Some(true) || self.water_reflections.unwrap_or(looks.water_reflections);
        looks.wet_reflections = self.wet.unwrap_or(looks.wet_reflections);
        looks.ground_mist = self.ground_mist.unwrap_or(looks.ground_mist);
        looks.depth_of_field = self.dof.unwrap_or(looks.depth_of_field);
        looks.tilt_shift = self.tilt_shift.unwrap_or(looks.tilt_shift);
        if let Some(amount) = self.dust {
            config.effects.dust.amount = amount;
        }

        let mut graphics = serde_json::to_value(&config.graphics)?;
        let mut effects = serde_json::to_value(&config.effects)?;
        overlay(&mut graphics, &self.settings.graphics, "graphics")?;
        overlay(&mut effects, &self.settings.effects, "effects")?;
        config.graphics =
            settings::Graphics::deserialize(&graphics).context("Invalid shot graphics")?;
        config.effects = serde_json::from_value(effects).context("Invalid shot effects")?;
        config.validate()?;
        args.view_height = config.camera.view_height;
        args.match_track_camera = self.follow_tilt.is_none();
        args.camera_tilt = config.camera.tilt;
        if let Some(hd) = hd {
            config.graphics.hd_cars = hd;
        }
        config.effects.hud = false;
        config.effects.show_replay_controls = false;
        // Use the game's own mapping for settings that also have launch flags.
        // The palette is captured in the replay, never resolve a new asset from a shot.
        for key in graphics.as_object().unwrap().keys() {
            if key != "palette" {
                core::options_state::apply_launch_option(
                    &mut args,
                    &config,
                    &format!("/graphics/{key}"),
                    Path::new("."),
                );
            }
        }
        args.preferences = config;
        args.camera = self.camera;
        Ok(args)
    }
}

pub fn render(input: &Capture, hd: Option<bool>) -> Result<()> {
    let (shot, args) = input.load(input.settings.as_deref(), hd)?;
    fs::create_dir(&input.output)?;
    let mut reference = Reader::open_verified(&input.replay)?;
    let (sim, args, track) = core::prepare_session(args)?;
    if args.terrain_reconstruction
        && reference.header["ready"]["track"]["source_format"] == "gr1-trk"
    {
        let terrain = &sim.log.manifest["terrain_reconstruction_asset"];
        ensure!(
            terrain["actual"] == "reconstructed",
            "GR1 upscaling failed: {terrain}"
        );
        eprintln!("Verified GR1 terrain reconstruction");
    }
    shot.validate_replay(&sim)?;
    let Shot {
        width,
        height,
        slot,
        native_dust,
        camera: mode,
        frames,
        ..
    } = shot;
    let mut app = App::new();
    app.add_plugins(
        GraphicsPlugins
            .build()
            .set(render::qa_tools::renderer(false))
            .disable::<bevy::winit::WinitPlugin>()
            .disable::<bevy::audio::AudioPlugin>()
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>()
            .set(WindowPlugin {
                primary_window: None,
                ..default()
            }),
    );
    app.add_plugins((
        core::ground_material::GroundPlugin,
        core::cloud_material::CloudPlugin,
    ));
    render::configure_atmosphere(&mut app);
    render::configure_overlay(&mut app);
    render::lighting::configure_shadows(&mut app);
    core::ui_font::configure(&mut app);
    app.world_mut().spawn(Window {
        resolution: (width, height).into(),
        focused: true,
        ..default()
    });
    app.finish();
    app.cleanup();
    render::start_prepared(app.world_mut(), sim, &args, track)?;
    let world = app.world_mut();
    if native_dust {
        // Use the source bursts at full opacity instead of the broad trail
        // optimised for the overhead game camera.
        world
            .resource_mut::<core::particle_debug::DebugControls>()
            .dust
            .stream = false;
    }
    ensure!(
        world.resource::<core::car::Visual>().0[slot]
            .hd_model
            .is_some()
            == args.hd_cars,
        "Requested model unavailable or overridden by the recorded car style"
    );
    let mut view = world.resource_mut::<ViewState>();
    view.paused = false;
    view.hud_hidden = true;
    view.replay_controls_hidden = true;
    view.follow_player = slot;
    let camera = world
        .query_filtered::<Entity, With<FollowCamera>>()
        .single(world)?;
    world.entity_mut(camera).insert(ShadowLodOrigin);
    let image = world
        .resource_mut::<Assets<Image>>()
        .add(Image::new_target_texture(
            width,
            height,
            TextureFormat::Rgba8UnormSrgb,
            None,
        ));
    for mut target in world
        .query_filtered::<&mut RenderTarget, Or<(With<FollowCamera>, With<IsDefaultUiCamera>)>>()
        .iter_mut(world)
    {
        // Scaled scenes already draw into an intermediate image read by the overlay.
        if matches!(*target, RenderTarget::Window(_)) {
            *target = RenderTarget::Image(image.clone().into());
        }
    }
    app.add_systems(
        Update,
        (
            core::track::update_surface,
            core::collision_scene::render::update,
            render::display_cars,
            render::cars::spin_wheels,
            render::cars::update_polygon_lights,
            core::simple_shadows::update,
            render::display,
            render::toggle_hud,
            core::rain_lights::update,
            core::tyre_trails::update,
            core::particle_render::update,
            core::particle_render::update_debris,
            core::particle_render::update_impacts,
            core::water_effects::update,
            render::update_shadows,
            (
                render::update_lighting,
                core::weather::update,
                core::local_water::update,
                core::water_material::update,
                core::headlights::update,
                core::light_fade::update,
            )
                .chain(),
        )
            .chain(),
    );
    app.add_systems(
        PostUpdate,
        render::cars::ground_tyres.before(reverserally_game::car_visual::place_standard_parts),
    );
    for (index, frame) in frames.iter().enumerate() {
        let world = app.world_mut();
        if mode.is_none() {
            world.resource_mut::<FreeCamera>().set_pose(frame.camera()?);
        }
        let before = frame.seek(&mut world.non_send_mut::<Simulation>())?;
        if index == 0 {
            let mut ready = 0;
            while ready < 8 {
                app.update();
                let cache = app.sub_app(RenderApp).world().resource::<PipelineCache>();
                if cache.waiting_pipelines().next().is_none() {
                    ready += 1;
                } else {
                    ready = 0;
                }
            }
            render::qa_tools::assert_valid_pipelines(&app);
        }
        let (send, receive) = mpsc::sync_channel(1);
        app.world_mut()
            .spawn(Screenshot::image(image.clone()))
            .observe(move |capture: On<ScreenshotCaptured>| {
                let _ = send.try_send(capture.image.clone());
            });
        let pixels = (0..300)
            .find_map(|_| {
                app.update();
                receive.try_recv().ok()
            })
            .context("No image returned by the offscreen camera")?;
        frame.verify(app.world(), &mut reference, before)?;
        render::qa_tools::assert_valid_pipelines(&app);
        let rgb = pixels
            .try_into_dynamic()
            .context("Read camera target")?
            .into_rgb8();
        ensure!(rgb.dimensions() == (width, height), "Wrong capture size");
        rgb.save(input.output.join(format!("{index:05}.png")))?;
    }
    Ok(())
}
