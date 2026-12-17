//! Acquire the window's swapchain image after the frame is encoded.
//!
//! wgpu's Vulkan acquire on Windows returns once the GPU has finished everything
//! submitted so far. Bevy acquires before it queues, sorts and encodes the
//! frame, so the GPU sits idle through that render-thread work. For a window
//! whose last camera alone writes the output, this plugin keeps that camera off
//! the swapchain, lets Bevy encode the frame, then acquires the image and draws
//! the camera's output blit itself. Everything is still submitted together:
//! submitting before the acquire would make the acquire wait for those passes.
//! Every other frame keeps Bevy's own order.
use bevy::{
    camera::{CameraOutputMode, ClearColorConfig, NormalizedRenderTarget},
    core_pipeline::{
        blit::{BlitPipeline, BlitPipelineKey},
        schedule::camera_driver,
    },
    ecs::{entity::EntityHashMap, system::SystemParam},
    prelude::*,
    render::{
        Extract, ExtractSchedule, GpuResourceAppExt, Render, RenderApp, RenderSystems,
        camera::{ExtractedCamera, SortedCamera, SortedCameras},
        diagnostic::RecordDiagnostics,
        render_resource::{
            BindGroup, BlendState, CachedRenderPipelineId, Extent3d, LoadOp, Operations,
            PipelineCache, RenderPassColorAttachment, RenderPassDescriptor,
            SpecializedRenderPipelines, StoreOp, TextureDescriptor, TextureDimension,
            TextureFormat, TextureUsages, TextureView, TextureViewId,
        },
        renderer::{
            RenderAdapterInfo, RenderContext, RenderDevice, RenderGraph, RenderGraphSystems,
        },
        settings::Backends,
        texture::OutputColorAttachment,
        view::{
            ExtractedWindows, ViewTarget, ViewTargetAttachments, clear_view_attachments,
            create_surfaces, prepare_windows, screenshot::Screenshot,
        },
    },
};

/// Steps of the late output in the root render graph, for profiling spans.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum LatePresentSystems {
    /// Waits for the swapchain image of each deferred window.
    Acquire,
    /// Encodes the output blit into that image.
    Blit,
}

pub struct LatePresentPlugin;

impl Plugin for LatePresentPlugin {
    fn build(&self, app: &mut App) {
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render
            .init_resource::<Deferred>()
            .init_resource::<CapturePending>()
            .init_gpu_resource::<Placeholder>()
            .add_systems(ExtractSchedule, extract_capture_pending)
            .add_systems(
                Render,
                defer_window_output
                    .in_set(RenderSystems::PrepareViews)
                    .after(clear_view_attachments)
                    .before(create_surfaces)
                    .before(prepare_windows),
            )
            .configure_sets(
                RenderGraph,
                (LatePresentSystems::Acquire, LatePresentSystems::Blit)
                    .chain()
                    .after(camera_driver)
                    .in_set(RenderGraphSystems::Render),
            )
            .add_systems(
                RenderGraph,
                (
                    (request_surface, prepare_windows)
                        .chain()
                        .run_if(|deferred: Res<Deferred>| deferred.is_active())
                        .in_set(LatePresentSystems::Acquire),
                    blit_to_surface.in_set(LatePresentSystems::Blit),
                ),
            );
    }
}

/// The deferred camera of a window this frame.
struct Output {
    camera: Entity,
    clear_color: ClearColorConfig,
    pipeline: CachedRenderPipelineId,
}

/// Windows whose swapchain image is acquired after encoding this frame.
#[derive(Resource, Default)]
pub struct Deferred {
    windows: EntityHashMap<Output>,
    /// Windows whose late acquire returned no image. They take Bevy's order
    /// next, which skips rendering while a window has no image to show.
    failed: Vec<Entity>,
}

impl Deferred {
    pub fn is_active(&self) -> bool {
        !self.windows.is_empty()
    }
}

/// A capture reads Bevy's own output attachment, so capture frames keep
/// Bevy's order.
#[derive(Resource, Default)]
struct CapturePending(bool);

fn extract_capture_pending(
    mut pending: ResMut<CapturePending>,
    captures: Extract<Query<(), With<Screenshot>>>,
) {
    pending.0 = !captures.is_empty();
}

/// Stands in for the swapchain image in the camera's view target. The
/// deferred camera skips its own output, so nothing draws to it.
#[derive(Resource)]
struct Placeholder(TextureView);

impl FromWorld for Placeholder {
    fn from_world(world: &mut World) -> Self {
        let texture = world
            .resource::<RenderDevice>()
            .create_texture(&TextureDescriptor {
                label: Some("late_present_placeholder"),
                size: Extent3d::default(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage: TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
        Self(texture.create_view(&default()))
    }
}

/// The wait this avoids is in wgpu's Vulkan backend on Windows. DX12 has no
/// such wait, and other platforms are unmeasured.
fn applies(adapter: &RenderAdapterInfo) -> bool {
    cfg!(target_os = "windows") && Backends::from(adapter.backend) == Backends::VULKAN
}

/// Whether a window's cameras, in render order, leave its output to the
/// last one alone. An earlier writer needs Bevy's own output order.
pub fn last_camera_alone_writes(
    mut modes: impl DoubleEndedIterator<Item = CameraOutputMode>,
) -> bool {
    let writes = |mode: &CameraOutputMode| matches!(mode, CameraOutputMode::Write { .. });
    modes.next_back().is_some_and(|last| writes(&last)) && !modes.any(|mode| writes(&mode))
}

fn targets(camera: &SortedCamera, window: Entity) -> bool {
    matches!(&camera.target, Some(NormalizedRenderTarget::Window(target)) if target.entity() == window)
}

/// The extracted cameras, both in render order and by entity.
#[derive(SystemParam)]
struct Cameras<'w, 's> {
    sorted: ResMut<'w, SortedCameras>,
    cameras: Query<'w, 's, &'static mut ExtractedCamera>,
}

/// The stand-in view target a skipped camera renders into.
#[derive(SystemParam)]
struct PlaceholderOutput<'w> {
    placeholder: Res<'w, Placeholder>,
    attachments: ResMut<'w, ViewTargetAttachments>,
}

/// What specializes Bevy's output blit for a window format.
#[derive(SystemParam)]
struct BlitSpecializer<'w> {
    pipeline_cache: ResMut<'w, PipelineCache>,
    blit: Res<'w, BlitPipeline>,
    pipelines: ResMut<'w, SpecializedRenderPipelines<BlitPipeline>>,
}

fn defer_window_output(
    mut deferred: ResMut<Deferred>,
    adapter: Res<RenderAdapterInfo>,
    capture: Res<CapturePending>,
    windows: Res<ExtractedWindows>,
    cameras: Cameras,
    output: PlaceholderOutput,
    specializer: BlitSpecializer,
) {
    let Cameras {
        mut sorted,
        mut cameras,
    } = cameras;
    let PlaceholderOutput {
        placeholder,
        mut attachments,
    } = output;
    let BlitSpecializer {
        mut pipeline_cache,
        blit,
        mut pipelines,
    } = specializer;
    deferred.windows.clear();
    let failed = std::mem::take(&mut deferred.failed);
    if !applies(&adapter) || capture.0 {
        return;
    }
    for window in windows.values() {
        // The format is known once the window has presented.
        let Some(format) = window.swap_chain_texture_view_format else {
            continue;
        };
        if window.needs_initial_present
            || window.size_changed
            || window.present_mode_changed
            || failed.contains(&window.entity)
        {
            continue;
        }
        let on_window = || {
            sorted
                .0
                .iter()
                .filter(|camera| targets(camera, window.entity))
        };
        if !last_camera_alone_writes(on_window().map(|camera| camera.output_mode)) {
            continue;
        }
        let Some(last) = sorted
            .0
            .iter_mut()
            .rfind(|camera| targets(camera, window.entity))
        else {
            continue;
        };
        let CameraOutputMode::Write {
            blend_state,
            clear_color,
        } = last.output_mode
        else {
            continue;
        };
        let Ok(mut camera) = cameras.get_mut(last.entity) else {
            continue;
        };
        let Some(target) = camera.target.clone() else {
            continue;
        };
        // Bevy's upscaling key for a writing camera; a later camera blends by default.
        let pipeline = pipelines.specialize(
            &pipeline_cache,
            &blit,
            BlitPipelineKey {
                target_format: format,
                blend_state: blend_state.or((camera.sorted_camera_index_for_target > 0)
                    .then_some(BlendState::ALPHA_BLENDING)),
                samples: 1,
                source_space: camera.compositing_space,
            },
        );
        pipeline_cache.block_on_render_pipeline(pipeline);
        // With no writing camera Bevy's own acquire skips the window, and the
        // placeholder keeps the camera's view target.
        last.output_mode = CameraOutputMode::Skip;
        camera.output_mode = CameraOutputMode::Skip;
        attachments.insert(
            target,
            OutputColorAttachment::new(placeholder.0.clone(), format),
        );
        deferred.windows.insert(
            window.entity,
            Output {
                camera: last.entity,
                clear_color,
                pipeline,
            },
        );
    }
}

/// Bevy acquires and presents a window with this request although no camera
/// writes to it.
fn request_surface(deferred: Res<Deferred>, mut windows: ResMut<ExtractedWindows>) {
    for window in deferred.windows.keys() {
        if let Some(window) = windows.get_mut(window) {
            window.needs_initial_present = true;
        }
    }
}

/// Bevy's output blit pipeline and the bind groups cached for each window's
/// source textures.
#[derive(SystemParam)]
struct BlitBindings<'w, 's> {
    pipeline_cache: Res<'w, PipelineCache>,
    blit: Res<'w, BlitPipeline>,
    bind_groups: Local<'s, EntityHashMap<Vec<(TextureViewId, BindGroup)>>>,
}

/// Bevy's upscaling pass for the deferred camera, into the image just acquired.
fn blit_to_surface(
    mut deferred: ResMut<Deferred>,
    windows: Res<ExtractedWindows>,
    views: Query<(&ViewTarget, &ExtractedCamera)>,
    clear_color: Res<ClearColor>,
    bindings: BlitBindings,
    mut ctx: RenderContext,
) {
    let BlitBindings {
        pipeline_cache,
        blit,
        mut bind_groups,
    } = bindings;
    let deferred = &mut *deferred;
    bind_groups.retain(|window, _| deferred.windows.contains_key(window));
    for (&entity, output) in &deferred.windows {
        let surface = windows.get(&entity).and_then(|window| {
            window
                .swap_chain_texture
                .as_ref()
                .and(window.swap_chain_texture_view.as_ref())
        });
        let (Some(surface), Ok((target, camera))) = (surface, views.get(output.camera)) else {
            deferred.failed.push(entity);
            continue;
        };
        let source = target.main_texture_view();
        // Post-processing alternates between the view target's two main textures.
        let cached = bind_groups.entry(entity).or_default();
        if !cached.iter().any(|(id, _)| *id == source.id()) {
            cached.truncate(1);
            let group = blit.create_bind_group(ctx.render_device(), source, &pipeline_cache);
            cached.insert(0, (source.id(), group));
        }
        let bind_group = &cached.iter().find(|(id, _)| *id == source.id()).unwrap().1;
        let clear = match output.clear_color {
            ClearColorConfig::Default => Some(clear_color.0),
            ClearColorConfig::Custom(color) => Some(color),
            ClearColorConfig::None => None,
        };
        let descriptor = RenderPassDescriptor {
            label: Some("upscaling"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: surface,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: clear.map_or(LoadOp::Load, |color| {
                        LoadOp::Clear(LinearRgba::from(color).into())
                    }),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        };
        let diagnostics = ctx.diagnostic_recorder();
        let diagnostics = diagnostics.as_deref();
        let span = diagnostics.time_span(ctx.command_encoder(), "upscaling");
        {
            let mut pass = ctx.command_encoder().begin_render_pass(&descriptor);
            if let Some(pipeline) = pipeline_cache.get_render_pipeline(output.pipeline) {
                if let Some(viewport) = &camera.viewport {
                    let (position, size) = (viewport.physical_position, viewport.physical_size);
                    pass.set_scissor_rect(position.x, position.y, size.x, size.y);
                }
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        span.end(ctx.command_encoder());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_sole_last_writer_is_deferred() {
        let write = CameraOutputMode::Write {
            blend_state: None,
            clear_color: ClearColorConfig::Default,
        };
        let skip = CameraOutputMode::Skip;
        let defers = |modes: &[CameraOutputMode]| last_camera_alone_writes(modes.iter().copied());
        // The race: a scene camera that skips its output, then the overlay.
        assert!(defers(&[skip, write]));
        assert!(defers(&[write]));
        // Loading draws a second writing camera over the race cameras.
        assert!(!defers(&[skip, write, write]));
        // Bevy shows an earlier writer without the later camera's passes.
        assert!(!defers(&[write, skip]));
        assert!(!defers(&[skip]));
        assert!(!defers(&[]));
    }
}
