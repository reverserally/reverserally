//! Coarse renderer spans to separate preparation from draw/submission waits.
use bevy::{
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        renderer::{RenderGraph, RenderGraphSystems},
    },
};
use reverserally_engine::ai_profile::RenderScope;
use reverserally_visual::late_present::{Deferred, LatePresentSystems};

#[derive(Resource, Default)]
struct Timers {
    total: Option<RenderScope>,
    phase: Option<RenderScope>,
    step: Option<RenderScope>,
    window: Option<RenderScope>,
    /// From the acquired swapchain image to the frame's final submit: render-
    /// thread work the GPU waits for before it can draw into that image.
    to_submit: Option<RenderScope>,
}

pub(super) fn register(app: &mut App) {
    use RenderSystems as S;
    let render = app
        .get_sub_app_mut(RenderApp)
        .expect("Renderer profiling requires the render app");
    render
        .init_resource::<Timers>()
        .add_systems(Render, begin.before(S::ExtractCommands))
        .add_systems(
            Render,
            prepared.after(S::PrepareBindGroups).before(S::Render),
        )
        .add_systems(Render, rendered.after(S::Render).before(S::Cleanup))
        .add_systems(Render, end.after(S::PostCleanup));
    // Nested preparation steps. Each closes the previous step and opens the next;
    // their sum is render_prepare plus the acquire wait inside PrepareViews.
    render.add_systems(
        Render,
        (
            step("render_prepare_specialize")
                .after(S::PrepareMeshes)
                .before(S::CreateViews),
            step("render_prepare_views")
                .after(S::Specialize)
                .before(S::PrepareViews),
            step("render_prepare_queue")
                .after(S::PrepareViews)
                .before(S::Queue),
            step("render_prepare_sort")
                .after(S::QueueSweep)
                .before(S::PhaseSort),
            step("render_prepare_resources")
                .after(S::PhaseSort)
                .before(S::Prepare),
            step("render_prepare_bind_groups")
                .after(S::PrepareResourcesFlush)
                .before(S::PrepareBindGroups),
        ),
    );
    render.add_systems(
        Render,
        (
            window_begin
                .in_set(S::PrepareViews)
                .before(bevy::render::view::prepare_windows),
            window_end
                .in_set(S::PrepareViews)
                .after(bevy::render::view::prepare_windows),
        ),
    );
    // A late-presented window waits for its image in the render graph instead.
    render.add_systems(
        RenderGraph,
        (
            late_window_begin
                .after(bevy::core_pipeline::schedule::camera_driver)
                .before(LatePresentSystems::Acquire),
            late_window_end
                .after(LatePresentSystems::Acquire)
                .before(LatePresentSystems::Blit),
            submitted.after(RenderGraphSystems::Submit),
        ),
    );
}

fn step(name: &'static str) -> impl FnMut(ResMut<Timers>) {
    move |mut timers: ResMut<Timers>| {
        timers.step.take();
        timers.step = Some(RenderScope::new(name, None));
    }
}

fn begin(mut timers: ResMut<Timers>) {
    timers.total = Some(RenderScope::new("render_total", None));
    timers.phase = Some(RenderScope::new("render_prepare", None));
    timers.step = Some(RenderScope::new("render_prepare_assets", None));
}
fn prepared(mut timers: ResMut<Timers>) {
    timers.step.take();
    timers.phase.take();
    timers.phase = Some(RenderScope::new("render_draw_submit", None));
}
fn rendered(mut timers: ResMut<Timers>) {
    timers.phase.take();
    timers.phase = Some(RenderScope::new("render_cleanup", None));
}
fn end(mut timers: ResMut<Timers>) {
    timers.phase.take();
    timers.total.take();
}
fn window_begin(mut timers: ResMut<Timers>) {
    timers.window = Some(RenderScope::new("window_acquire", None));
}
fn window_end(mut timers: ResMut<Timers>, deferred: Res<Deferred>) {
    if deferred.is_active() {
        // Nothing was acquired here; the late spans below cover this frame.
        std::mem::forget(timers.window.take());
        return;
    }
    timers.window.take();
    timers.to_submit = Some(RenderScope::new("acquire_to_submit", None));
}
fn late_window_begin(mut timers: ResMut<Timers>, deferred: Res<Deferred>) {
    if deferred.is_active() {
        timers.window = Some(RenderScope::new("window_acquire", None));
    }
}
fn late_window_end(mut timers: ResMut<Timers>, deferred: Res<Deferred>) {
    if deferred.is_active() {
        timers.window.take();
        timers.to_submit = Some(RenderScope::new("acquire_to_submit", None));
    }
}
fn submitted(mut timers: ResMut<Timers>) {
    timers.to_submit.take();
}
