//! Progress of the AI line optimizer, which runs on the editor's file worker.
use bevy_egui::egui::{self, Color32};
use reverserally_editor_core::track_editor::{
    Document,
    optimize::{Outcome, Progress},
};
use reverserally_engine::terrain_materials::Control;
use std::sync::{Arc, Mutex};

/// Iterations in a row without a gain before the optimizer stops by itself.
pub(super) const PATIENCE: usize = 50;

/// An optimization running on the file worker.
pub(super) struct Running {
    pub control: Control,
    pub progress: Arc<Mutex<Progress>>,
    /// The document being optimized; the result applies only while unchanged.
    pub before: Document,
    cars: Vec<String>,
    patience: usize,
    stopping: bool,
}
impl Running {
    pub fn new(before: Document, cars: Vec<String>, patience: usize) -> Self {
        Self {
            control: Control::default(),
            progress: Arc::default(),
            before,
            cars,
            patience,
            stopping: false,
        }
    }

    pub fn window(&mut self, ctx: &egui::Context) {
        let progress = self.progress.lock().unwrap().clone();
        egui::Modal::new("optimize_progress".into()).show(ctx, |ui| {
            ui.set_max_width(460.);
            ui.heading("Optimizing the AI line");
            ui.horizontal(|ui| {
                ui.spinner();
                if progress.original.is_empty() {
                    ui.label("Driving the track's own AI line…");
                } else {
                    ui.label(format!("Iteration {}", progress.iterations));
                }
            });
            if !progress.original.is_empty() {
                ui.weak(format!(
                    "{} iterations since the last gain; stops after {} without one.",
                    progress.since_best, self.patience
                ));
            }
            laps(ui, &self.cars, &progress);
            let label = if self.stopping {
                "Stopping…"
            } else {
                "Stop and apply the best line"
            };
            if ui
                .add_enabled(!self.stopping, egui::Button::new(label))
                .clicked()
            {
                self.stopping = true;
                self.control.cancel();
            }
        });
    }
}

/// Each car's lap on the track's own line and the best found, with the gain.
fn laps(ui: &mut egui::Ui, cars: &[String], progress: &Progress) {
    let mut total = None::<f64>;
    egui::Grid::new("optimize_laps")
        .striped(true)
        .num_columns(4)
        .show(ui, |ui| {
            for heading in ["Car", "Track's line", "Best found", "Gain"] {
                ui.strong(heading);
            }
            ui.end_row();
            for (i, car) in cars.iter().enumerate() {
                // Empty while the cars still drive the track's own line.
                let original = progress.original.get(i).copied();
                let best = progress.best.as_ref().and_then(|b| b.get(i)).copied();
                ui.label(car);
                ui.label(match original {
                    None => "…".into(),
                    Some(None) => "no lap".into(),
                    Some(Some(s)) => format!("{s:.2} s"),
                });
                let original = original.flatten();
                ui.label(best.map_or_else(|| "–".into(), |s| format!("{s:.2} s")));
                match original.zip(best) {
                    Some((original, best)) => {
                        delta(ui, best - original);
                        *total.get_or_insert(0.) += best - original;
                    }
                    None => {
                        ui.label("–");
                    }
                }
                ui.end_row();
            }
            if let Some(total) = total {
                ui.strong("Total");
                ui.label("");
                ui.label("");
                delta(ui, total);
                ui.end_row();
            }
        });
}

fn delta(ui: &mut egui::Ui, seconds: f64) {
    let color = if seconds < 0. {
        Color32::LIGHT_GREEN
    } else if seconds > 0. {
        Color32::LIGHT_RED
    } else {
        ui.visuals().text_color()
    };
    ui.colored_label(color, format!("{seconds:+.2} s"));
}

/// The status line once the optimizer has stopped.
pub(super) fn summary(outcome: &Outcome) -> String {
    let p = &outcome.progress;
    let why = if outcome.stopped {
        "stopped"
    } else {
        "no further gains"
    };
    let Some(best) = &p.best else {
        return format!(
            "AI line kept: no faster line in {} iterations ({why})",
            p.iterations
        );
    };
    let gain: f64 = p
        .original
        .iter()
        .zip(best)
        .filter_map(|(original, best)| original.map(|o| o - best))
        .sum();
    let gain = if p.original.iter().all(Option::is_some) {
        format!("{gain:.2} s faster across {} cars", best.len())
    } else {
        "every car now finishes a lap".into()
    };
    format!(
        "AI line optimized: {gain} after {} iterations ({why}) • Undo restores the previous line",
        p.iterations
    )
}
