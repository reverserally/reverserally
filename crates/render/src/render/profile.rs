//! Opt-in frame work capture; no measurements affect simulation or rendering.
use super::*;
use std::collections::BTreeMap;

pub(super) fn collect(
    sim: NonSend<Simulation>,
    effects: Res<reverserally_core::particle_debug::DebugControls>,
    diagnostics: Option<Res<bevy::diagnostic::DiagnosticsStore>>,
    mut seen: Local<BTreeMap<String, bevy::platform::time::Instant>>,
) {
    use reverserally_engine::ai_profile;
    if !ai_profile::frame_active() {
        return;
    }
    let mut values = Vec::new();
    if let Some(store) = diagnostics {
        for diagnostic in store.iter() {
            let path = diagnostic.path().to_string();
            if !path.starts_with("render/")
                || !(path.ends_with("/elapsed_gpu") || path.ends_with("/elapsed_cpu"))
            {
                continue;
            }
            if let Some(m) = diagnostic.measurement()
                && seen.get(&path) != Some(&m.time)
            {
                seen.insert(path.clone(), m.time);
                values.push((path, m.value, m.time.elapsed().as_secs_f64() * 1000.));
            }
        }
    }
    ai_profile::finish_frame(
        sim.current.source_tick,
        values,
        serde_json::json!({
            "clouds":effects.drawn, "trail_segments":effects.trail_segments,
            "trail_coverage":effects.trail_coverage, "effects_limited":effects.limited,
            "particles":sim.bridge.particles.as_ref().map_or(0, |p| p.frame.items.len()),
            "recording_queue_bytes_current_peak":sim.recorder_queue_memory(),
            "recording_capture_bytes":sim.recorder_capture_memory(),
            "rewind_retained_bytes":sim.rewind_memory().map(|m| m.total_bytes())
        }),
    );
}
