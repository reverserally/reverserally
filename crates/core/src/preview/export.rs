//! Windowless track camera captures. One renderer per batch, initialized only on demand.
use super::{Framing, PreviewPlugin, spawn_view, view_ready};
use crate::graphics::{Antialiasing, Settings, ShadowMode, TerrainFilter};
use anyhow::{Context, Result, bail, ensure};
use bevy::{
    prelude::*,
    render::{
        RenderApp,
        render_resource::{CachedPipelineState, PipelineCache, PollType},
        renderer::RenderDevice,
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
};
use reverserally_visual::graphics_plugins::GraphicsPlugins;
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct CameraExporter {
    app: Option<App>,
    failed: bool,
}

impl CameraExporter {
    pub fn render(
        &mut self,
        mut track: crate::track::Asset,
        size: u32,
    ) -> Result<image::DynamicImage> {
        ensure!((32..=512).contains(&size), "Invalid camera preview size");
        ensure!(!self.failed, "Camera renderer unavailable");
        let graphics = Settings::from_options(
            TerrainFilter::Classic,
            false,
            ShadowMode::Full,
            Antialiasing::Msaa4,
            2048,
            4,
        );
        track.validate()?;
        track.prepare_preview_material()?;
        if let Some(scenery) = &mut track.scenery {
            scenery.prepare_quietly(graphics);
        }
        // Bevy panics if it cannot acquire an adapter. Retire a failed renderer,
        // keeping the remaining CPU exports and the ordered batch report usable.
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let app = self.app.get_or_insert_with(offscreen_app);
            let (entities, image) = spawn_view(
                app.world_mut(),
                &track,
                graphics,
                None,
                Framing::TrackCamera { size },
            )?;
            let result = capture(app, image);
            for entity in entities {
                app.world_mut().despawn(entity);
            }
            result
        }))
        .unwrap_or_else(|_| {
            self.failed = true;
            bail!("Cannot render track camera view. Check the graphics adapter and driver")
        })
    }
}

fn offscreen_app() -> App {
    let mut app = App::new();
    app.add_plugins(
        GraphicsPlugins
            .build()
            .disable::<bevy::winit::WinitPlugin>()
            .disable::<bevy::audio::AudioPlugin>()
            .disable::<bevy::log::LogPlugin>()
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>()
            .set(WindowPlugin {
                primary_window: None,
                ..default()
            }),
    );
    app.add_plugins((crate::ground_material::GroundPlugin, PreviewPlugin));
    // Keep flag cloth and other time-based effects at the same pose regardless
    // of shader compilation time or the order of tracks in the batch.
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::ZERO,
    ));
    app.finish();
    app.cleanup();
    app.update();
    app
}

fn capture(app: &mut App, image: Handle<Image>) -> Result<image::DynamicImage> {
    let started = Instant::now();
    for frame in 1.. {
        app.update();
        ensure!(
            started.elapsed() < Duration::from_secs(60),
            "Track preview pipelines did not become ready"
        );
        if view_ready(app.world(), frame) {
            break;
        }
    }
    let pipelines = app.sub_app(RenderApp).world().resource::<PipelineCache>();
    for pipeline in pipelines.pipelines() {
        if let CachedPipelineState::Err(error) = &pipeline.state {
            bail!("Preview shader failed: {error}");
        }
    }
    let (send, receive) = mpsc::channel();
    app.world_mut().spawn(Screenshot::image(image)).observe(
        move |event: On<ScreenshotCaptured>| {
            let _ = send.send(event.image.clone());
        },
    );
    loop {
        app.update();
        if let Ok(image) = receive.try_recv() {
            let mut png = image
                .try_into_dynamic()
                .context("Read camera image")?
                .into_rgba8();
            // MSAA resolves against transparent black in linear light. PNG
            // stores straight alpha, so undo coverage before encoding edges.
            for pixel in png.pixels_mut() {
                let alpha = pixel[3];
                if alpha != 0 && alpha != 255 {
                    for channel in &mut pixel.0[..3] {
                        let linear = Srgba::gamma_function(f32::from(*channel) / 255.);
                        let straight = linear * 255. / f32::from(alpha);
                        *channel = (Srgba::gamma_function_inverse(straight) * 255.).round() as u8;
                    }
                }
            }
            return Ok(image::DynamicImage::ImageRgba8(png));
        }
        ensure!(
            started.elapsed() < Duration::from_secs(70),
            "Track camera capture timed out"
        );
        app.world()
            .resource::<RenderDevice>()
            .poll(PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(10)),
            })
            .context("Wait for camera image")?;
    }
}
