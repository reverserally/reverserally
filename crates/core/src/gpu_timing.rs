//! Opt-in benchmark instrumentation; never active in ordinary play.
use bevy::{
    core_pipeline::{
        mip_generation::experimental::depth::early_downsample_depth,
        schedule::{Core3d, Core3dSystems},
    },
    ecs::schedule::ScheduleCleanupPolicy,
    pbr::{
        Shadow, ShadowView, ViewLightEntities, early_prepass_build_indirect_parameters,
        late_prepass_build_indirect_parameters, main_build_indirect_parameters,
        per_view_shadow_pass,
    },
    prelude::*,
    render::{
        RenderApp,
        diagnostic::{RecordDiagnostics, RenderDiagnosticsPlugin},
        occlusion_culling::OcclusionCulling,
        render_phase::ViewBinnedRenderPhases,
        render_resource::{RenderPassDescriptor, StoreOp},
        renderer::{RenderContext, ViewQuery},
        view::ExtractedView,
    },
};

pub struct Plugin;
#[cfg(feature = "ai-profile")]
mod materials;
#[cfg(feature = "ai-profile")]
mod phases;
pub fn enabled(args: &crate::Args) -> bool {
    if args.benchmark_gpu_timings {
        return true;
    }
    #[cfg(feature = "ai-profile")]
    {
        reverserally_engine::ai_profile::render_enabled()
    }
    #[cfg(not(feature = "ai-profile"))]
    {
        false
    }
}
impl bevy::app::Plugin for Plugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(RenderDiagnosticsPlugin);
        #[cfg(feature = "ai-profile")]
        if reverserally_engine::ai_profile::render_enabled() {
            materials::register(app);
            phases::register(app);
        }
    }
    fn finish(&self, app: &mut App) {
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        // Preserve Bevy's scheduling dependencies while adding a diagnostic
        // span to its otherwise uninstrumented directional shadow draw.
        let world = render_app.world_mut();
        let mut schedule = world.resource_mut::<Schedules>().remove(Core3d).unwrap();
        for late in [false, true] {
            let removed = if late {
                schedule.remove_systems_in_set(
                    per_view_shadow_pass::<true>,
                    world,
                    ScheduleCleanupPolicy::RemoveSystemsOnly,
                )
            } else {
                schedule.remove_systems_in_set(
                    per_view_shadow_pass::<false>,
                    world,
                    ScheduleCleanupPolicy::RemoveSystemsOnly,
                )
            }
            .expect("Bevy directional shadow pass");
            assert_eq!(removed, 1);
        }
        schedule.add_systems((
            timed_shadows::<false>
                .after(early_prepass_build_indirect_parameters)
                .before(early_downsample_depth)
                .before(timed_shadows::<true>),
            timed_shadows::<true>
                .after(late_prepass_build_indirect_parameters)
                .before(main_build_indirect_parameters)
                .before(Core3dSystems::MainPass),
        ));
        world.resource_mut::<Schedules>().insert(schedule);
    }
}

// Same draw, attachments and late-pass gate as Bevy 0.19.1 light.rs;
// only the diagnostic span is added. No extra shadow draw or GPU wait.
fn timed_shadows<const LATE: bool>(
    world: &World,
    view: ViewQuery<&ViewLightEntities>,
    views: Query<(&ShadowView, &ExtractedView, Has<OcclusionCulling>)>,
    phases: Res<ViewBinnedRenderPhases<Shadow>>,
    mut ctx: RenderContext,
) {
    for entity in view.into_inner().lights.iter().copied() {
        let Ok((shadow, extracted, occlusion)) = views.get(entity) else {
            continue;
        };
        if LATE && !occlusion {
            continue;
        }
        let Some(phase) = phases.get(&extracted.retained_view_entity) else {
            continue;
        };
        let diagnostics = ctx.diagnostic_recorder();
        let diagnostics = diagnostics.as_deref();
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some(&shadow.pass_name),
            color_attachments: &[],
            depth_stencil_attachment: Some(shadow.depth_attachment.get_attachment(StoreOp::Store)),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let span = diagnostics.pass_span(&mut pass, "directional_shadows");
        if let Err(error) = phase.render(&mut pass, world, entity) {
            error!("Shadow timing draw failed: {error:?}");
        }
        span.end(&mut pass);
    }
}
