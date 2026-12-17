//! The read-only view of the editor that UI scripts wait for and check.
use super::*;
use crate::car_editor_ui::{CarEditor, Mode};

/// The editor as a UI script reads it.
pub struct ScriptView {
    /// `track` or `car`: the document the window shows.
    pub mode: &'static str,
    /// The track editor's `2d` map or `3d` preview.
    pub view: &'static str,
    /// The shown document's file name, an unsaved track's suggested name, or
    /// none.
    pub document: Option<String>,
    /// The track layer the tools edit, as its row is labelled: the 2D map's
    /// active layer, or the 3D preview's guidance layer.
    pub layer: Option<&'static str>,
    /// The status bar text.
    pub status: String,
    /// Running worker tasks: `file`, `gr1_import`, `optimizer`, `simulation`.
    pub tasks: Vec<&'static str>,
    /// The AI line optimizer's iterations and, once a corridor beats the
    /// track's own line, the seconds it gains summed over the cars.
    pub optimizer: Option<(usize, Option<f64>)>,
}

pub fn script_view(world: &World) -> Option<ScriptView> {
    let e = world.get_resource::<Editor>()?;
    let mode = world.get_resource::<Mode>().copied().unwrap_or_default();
    let preview = world.get_resource::<crate::editor_preview::Preview>();
    let three_d = preview.is_some_and(|p| p.enabled);
    let gr1 = e.history.as_ref().is_some_and(|h| h.document.is_gr1());
    let name = |layer: Layer| {
        layers(gr1)
            .find(|(l, _, _)| *l == layer)
            .map(|(_, name, _)| name)
    };
    let layer = if three_d {
        preview.and_then(|p| p.guidance).and_then(name)
    } else {
        name(e.layer)
    };
    let optimizer = e.optimizing.as_ref().map(|running| {
        let progress = running.progress.lock().unwrap();
        let gain = progress.best.as_ref().map(|best| {
            progress
                .original
                .iter()
                .zip(best)
                .filter_map(|(original, best)| original.map(|o| o - best))
                .sum()
        });
        (progress.iterations, gain)
    });
    let mut tasks = Vec::new();
    if e.job.is_some() && e.optimizing.is_none() && e.import_control.is_none() {
        tasks.push("file");
    }
    if e.import_control.is_some() {
        tasks.push("gr1_import");
    }
    if e.optimizing.is_some() {
        tasks.push("optimizer");
    }
    if e.simulation.running() {
        tasks.push("simulation");
    }
    let (document, status) = match mode {
        Mode::Track => (
            e.history.as_ref().map(|_| match &e.path {
                Some(path) => file_name(path),
                None => e.suggested_name.clone(),
            }),
            e.status.clone(),
        ),
        Mode::Car => {
            let cars = world.get_resource::<CarEditor>()?;
            let (path, status) = cars.script_view();
            (path.map(file_name), status.to_owned())
        }
    };
    Some(ScriptView {
        mode: match mode {
            Mode::Track => "track",
            Mode::Car => "car",
        },
        view: if three_d { "3d" } else { "2d" },
        document,
        layer,
        status,
        tasks,
        optimizer,
    })
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
