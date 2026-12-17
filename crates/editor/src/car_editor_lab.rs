//! Handling lab: AI lap estimates for the edited car against a baseline, in
//! disposable native worlds, and test drives in this game window. Estimates
//! never write files, records or settings; test drives write only temporary
//! files and run as untracked Hotlap sessions.
use super::CarEditor;
use anyhow::Context;
use bevy_egui::egui::{self, Color32, RichText};
use reverserally_editor_core::car_editor::{Car, Document};
use reverserally_editor_core::track_editor::{
    Document as Track,
    simulation::{Driver, Request, Reset, Update, Worker},
};
use reverserally_engine::{
    assets::{car::Car as GameCar, records::read_bounded, track::MAX_SIZE},
    physics::records::Definition,
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    thread::JoinHandle,
};

/// Baseline and edited estimates; `None` while running.
type Results = [Option<Result<f64, String>>; 2];

const BASELINE: u64 = 1;
const EDITED: u64 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Baseline {
    Saved,
    Car(u64),
}

#[derive(Clone, PartialEq)]
struct Key {
    track: u64,
    skill: u8,
    baseline: Definition,
    edited: Definition,
}

/// The lab's chosen track. `path` is the saved file it came from, if any;
/// unsaved Track mode documents are written to a temporary file for test drives.
struct LabTrack {
    label: String,
    document: Track,
    serial: u64,
    path: Option<PathBuf>,
}

pub struct Lab {
    track: Option<LabTrack>,
    drive: Drive,
    loading: Option<JoinHandle<anyhow::Result<(String, Track, PathBuf)>>>,
    track_serial: u64,
    skill: u8,
    baseline: Baseline,
    worker: Option<Worker>,
    running: Option<Key>,
    results: Option<(Key, Results)>,
    error: Option<String>,
}
impl Default for Lab {
    fn default() -> Self {
        Self {
            track: None,
            drive: Drive::default(),
            loading: None,
            track_serial: 0,
            skill: 100,
            baseline: Baseline::Saved,
            worker: None,
            running: None,
            results: None,
            error: None,
        }
    }
}

impl Lab {
    /// A new pack invalidates baselines and results; the track stays.
    pub fn clear(&mut self) {
        self.cancel();
        self.results = None;
        self.baseline = Baseline::Saved;
    }
    /// Saving moves the "last saved" baseline.
    pub fn saved_changed(&mut self) {}
    fn cancel(&mut self) {
        if let Some(w) = &mut self.worker {
            w.cancel();
        }
        self.running = None;
    }
    pub fn poll(&mut self) {
        self.drive.poll();
        if let Some(job) = self.loading.take_if(|j| j.is_finished()) {
            match job
                .join()
                .unwrap_or_else(|_| Err(anyhow::anyhow!("Track loader stopped")))
            {
                Ok((label, track, path)) => self.set_track(label, track, Some(path)),
                Err(e) => self.error = Some(format!("{e:#}")),
            }
        }
        let (Some(worker), Some(key)) = (&self.worker, &self.running) else {
            return;
        };
        let generation = worker.generation;
        for update in worker.drain() {
            if let Update::Estimate {
                generation: g,
                id,
                result,
            } = update
                && g == generation
            {
                let results = match &mut self.results {
                    Some((k, r)) if k == key => r,
                    _ => {
                        self.results = Some((key.clone(), [None, None]));
                        &mut self.results.as_mut().unwrap().1
                    }
                };
                results[usize::from(id == EDITED)] = Some(result);
            }
        }
        if self
            .results
            .as_ref()
            .is_some_and(|(k, r)| Some(k) == self.running.as_ref() && r.iter().all(Option::is_some))
        {
            self.running = None;
        }
    }
    fn set_track(&mut self, label: String, document: Track, path: Option<PathBuf>) {
        self.cancel();
        self.track_serial += 1;
        self.track = Some(LabTrack {
            label,
            document,
            serial: self.track_serial,
            path,
        });
        self.error = None;
    }
    /// A prepared test drive for the game to start; taken once.
    pub fn take_test_drive(&mut self) -> Option<TestDrive> {
        self.drive.ready.take()
    }
    pub(super) fn load_track(&mut self, path: PathBuf) {
        self.loading = Some(std::thread::spawn(move || load(path)));
    }
}

fn load(path: PathBuf) -> anyhow::Result<(String, Track, PathBuf)> {
    let bytes = read_bounded(&path, MAX_SIZE)?;
    let track = if bytes.starts_with(b"GR2TRK") {
        Track::decode(&bytes)?
    } else {
        Track::decode_trk(&bytes)?
    };
    let label = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    Ok((label, track, path))
}

fn driver(id: u64, record: &Definition, skill: u8) -> anyhow::Result<Driver> {
    let mut car = GameCar::decode(&record.raw)?;
    car.validate_handling()?;
    car.hd = None;
    Ok(Driver {
        id,
        car: Arc::new(car),
        skill,
        reset: Reset::Start,
        reset_serial: 0,
    })
}

/// `open_track` is Track mode's document and, when unmodified, its file.
pub fn panel(ui: &mut egui::Ui, e: &mut CarEditor, open_track: Option<(&Track, Option<&Path>)>) {
    super::tools::section(ui, "Handling lab");
    ui.weak(
        "Estimates the AI's average of three flying laps in a private simulation, \
         without traffic, damage, fuel or tyre wear. Results compare cars; they are not race predictions.",
    );
    ui.add_space(4.);
    let lab = &mut e.lab;
    ui.horizontal(|ui| {
        ui.label("Track");
        ui.label(
            lab.track
                .as_ref()
                .map_or("none".to_owned(), |t| t.label.clone()),
        );
    });
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                open_track.is_some(),
                egui::Button::new("Use Track mode's track"),
            )
            .on_disabled_hover_text("Open a track in Track mode first")
            .clicked()
            && let Some((track, path)) = open_track
        {
            // GR1 tracks store no name; they go by their file's.
            let name = track.text(0).trim().to_owned();
            let name = if name.is_empty() {
                path.and_then(Path::file_stem)
                    .map_or("Untitled".into(), |s| s.to_string_lossy().into_owned())
            } else {
                name
            };
            lab.set_track(
                format!("{name} (Track mode)"),
                track.clone(),
                path.map(Path::to_path_buf),
            );
        }
        if ui
            .add_enabled(lab.loading.is_none(), egui::Button::new("Choose track…"))
            .clicked()
        {
            e.file_dialog.request(
                super::CarFile::LabTrack,
                super::DialogKind::Open,
                rfd::AsyncFileDialog::new()
                    .set_title("Track for the handling lab")
                    .add_filter("GeneRally tracks (GR2 / GR1)", &["track", "trk"]),
            );
        }
    });
    ui.horizontal(|ui| {
        ui.label("AI skill");
        ui.add(egui::DragValue::new(&mut lab.skill).range(0..=200));
    });
    let Some(car) = e.current().cloned() else {
        return;
    };
    test_drive(ui, e, &car);
    ui.separator();
    let saved = e
        .history
        .as_ref()
        .and_then(|h| h.saved())
        .and_then(|d| d.car(car.id))
        .cloned();
    let others: Vec<(u64, String)> = e
        .document()
        .map(|d| {
            d.cars
                .iter()
                .filter(|c| c.id != car.id)
                .map(|c| (c.id, c.name()))
                .collect()
        })
        .unwrap_or_default();
    let lab = &mut e.lab;
    egui::ComboBox::from_label("Compare with")
        .selected_text(match lab.baseline {
            Baseline::Saved => "Last saved version".to_owned(),
            Baseline::Car(id) => others
                .iter()
                .find(|o| o.0 == id)
                .map_or("Removed car".into(), |o| o.1.trim().to_owned()),
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut lab.baseline, Baseline::Saved, "Last saved version");
            for (id, name) in &others {
                ui.selectable_value(&mut lab.baseline, Baseline::Car(*id), name.trim());
            }
        });
    let baseline = match lab.baseline {
        Baseline::Saved => saved.map(|c| c.record),
        Baseline::Car(id) => e
            .document()
            .and_then(|d| d.car(id))
            .map(|c| c.record.clone()),
    };
    let lab = &mut e.lab;
    let Some(baseline) = baseline else {
        ui.weak("This car has no saved version yet; choose another car to compare with.");
        return;
    };
    let key = lab.track.as_ref().map(|t| Key {
        track: t.serial,
        skill: lab.skill,
        baseline: baseline.clone(),
        edited: car.record.clone(),
    });
    ui.horizontal(|ui| {
        let can_run = key.is_some() && lab.running.is_none();
        if ui
            .add_enabled(can_run, egui::Button::new("Run laps"))
            .clicked()
            && let (Some(key), Some(track)) = (key.clone(), &lab.track)
        {
            match (
                driver(BASELINE, &key.baseline, key.skill),
                driver(EDITED, &key.edited, key.skill),
            ) {
                (Ok(a), Ok(b)) => {
                    let worker = lab.worker.get_or_insert_with(|| Worker::new(true));
                    worker.submit(Request {
                        document: track.document.clone(),
                        drivers: vec![a, b],
                    });
                    lab.results = Some((key.clone(), [None, None]));
                    lab.running = Some(key);
                    lab.error = None;
                }
                (Err(e), _) | (_, Err(e)) => lab.error = Some(format!("{e:#}")),
            }
        }
        if lab.running.is_some() {
            ui.spinner();
            if ui.button("Stop").clicked() {
                lab.cancel();
            }
        }
    });
    if let Some(error) = &lab.error {
        ui.colored_label(Color32::from_rgb(235, 95, 85), error);
    }
    let Some((result_key, results)) = &lab.results else {
        if lab.track.is_none() {
            ui.weak("Choose a track to start.");
        }
        return;
    };
    let stale = key.as_ref() != Some(result_key);
    let format = |r: &Option<Result<f64, String>>| match r {
        None => "running…".to_owned(),
        Some(Ok(s)) => format!("{:.0}:{:06.3}", (s / 60.).floor(), s % 60.),
        Some(Err(e)) => format!("unavailable: {e}"),
    };
    egui::Grid::new("lab_results")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Baseline");
            ui.monospace(format(&results[0]));
            ui.end_row();
            ui.label("Edited");
            ui.monospace(format(&results[1]));
            ui.end_row();
            if let (Some(Ok(a)), Some(Ok(b))) = (&results[0], &results[1]) {
                let delta = b - a;
                ui.label("Difference");
                let color = if delta < -0.0005 {
                    Color32::from_rgb(110, 210, 130)
                } else if delta > 0.0005 {
                    Color32::from_rgb(235, 120, 100)
                } else {
                    Color32::GRAY
                };
                ui.label(
                    RichText::new(format!("{delta:+.3} s/lap"))
                        .color(color)
                        .strong(),
                );
                ui.end_row();
            }
        });
    if stale && lab.running.is_none() {
        ui.colored_label(
            Color32::from_rgb(235, 185, 80),
            "The car, baseline, skill or track changed; run again for current results.",
        );
    }
}

/// Files for one test drive: the current car as a one-car pack and the lab's
/// track. The game starts an untracked Hotlap with them in this window.
#[derive(Debug)]
pub struct TestDrive {
    pub car: PathBuf,
    pub track: PathBuf,
    pub colors: [[u8; 3]; 2],
}

/// Temporary packs and tracks live in a per-editor directory, removed when
/// the editor closes.
#[derive(Default)]
struct Drive {
    directory: Option<PathBuf>,
    job: Option<JoinHandle<anyhow::Result<TestDrive>>>,
    ready: Option<TestDrive>,
    status: Option<String>,
    error: Option<String>,
}
impl Drive {
    fn poll(&mut self) {
        if let Some(job) = self.job.take_if(|j| j.is_finished()) {
            match job
                .join()
                .unwrap_or_else(|_| Err(anyhow::anyhow!("Test drive preparation stopped")))
            {
                Ok(drive) => self.ready = Some(drive),
                Err(e) => self.error = Some(format!("{e:#}")),
            }
            self.status = None;
        }
    }
    fn directory(&mut self) -> anyhow::Result<PathBuf> {
        if let Some(d) = &self.directory {
            return Ok(d.clone());
        }
        let d =
            std::env::temp_dir().join(format!("reverserally-test-drive-{}", std::process::id()));
        std::fs::create_dir_all(&d)?;
        self.directory = Some(d.clone());
        Ok(d)
    }
}
impl Drop for Drive {
    fn drop(&mut self) {
        // Removal is best effort; a finished session no longer reads these files.
        if let Some(d) = &self.directory {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}

struct Launch {
    car: Car,
    palette: Vec<[u8; 3]>,
    colors: [[u8; 3]; 2],
    track: Result<PathBuf, Track>,
    directory: PathBuf,
}

/// Write the car, and the track when it has unsaved changes, on a worker.
fn prepare(job: Launch) -> anyhow::Result<TestDrive> {
    let id = reverserally_engine::profiles::new_id();
    let car = job.directory.join(format!("{id}.car"));
    let pack = reverserally_editor_core::car_editor::pack::write(
        &Document {
            cars: vec![job.car],
            trailer: None,
        },
        &job.palette,
    )?;
    std::fs::write(&car, pack).context("Cannot write the test drive car")?;
    let track = match job.track {
        Ok(path) => path,
        Err(document) => {
            let path = job.directory.join(format!("{id}.{}", document.extension()));
            std::fs::write(&path, document.encode()?)
                .context("Cannot write the test drive track")?;
            path
        }
    };
    Ok(TestDrive {
        car,
        track,
        colors: job.colors,
    })
}

fn test_drive(ui: &mut egui::Ui, e: &mut CarEditor, car: &Car) {
    let palette = e.palette_colors();
    let colors = e.colors;
    let lab = &mut e.lab;
    ui.horizontal(|ui| {
        let ready = lab.track.is_some() && lab.drive.job.is_none() && lab.drive.ready.is_none();
        if ui
            .add_enabled(ready, egui::Button::new("Test drive"))
            .on_hover_text(
                "Drive the current, unsaved car on the lab's track in this window. \
                 Laps are not added to lap history, records or statistics. \
                 End the session from the pause menu to return here.",
            )
            .on_disabled_hover_text("Choose a track first")
            .clicked()
            && let Some(track) = &lab.track
        {
            lab.drive.error = None;
            match lab.drive.directory() {
                Ok(directory) => {
                    let job = Launch {
                        car: car.clone(),
                        palette,
                        colors,
                        track: track.path.clone().ok_or_else(|| track.document.clone()),
                        directory,
                    };
                    lab.drive.status = Some("Preparing the test drive…".into());
                    lab.drive.job = Some(std::thread::spawn(move || prepare(job)));
                }
                Err(e) => lab.drive.error = Some(format!("{e:#}")),
            }
        }
        if lab.drive.job.is_some() {
            ui.spinner();
        }
    });
    if let Some(status) = &lab.drive.status {
        ui.weak(status);
    }
    if let Some(error) = &lab.drive.error {
        ui.colored_label(Color32::from_rgb(235, 95, 85), error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_drive_writes_the_current_car_and_only_an_unsaved_track() {
        let root = std::path::PathBuf::from(env!("GAME_ROOT"));
        let directory = std::env::temp_dir().join(format!(
            "rr-test-drive-{}",
            reverserally_engine::profiles::new_id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let doc = pack::read(&std::fs::read(root.join("assets/cars/RR/ReverseRally.car")).unwrap())
            .unwrap();
        let saved = root.join("assets/tracks/RR/Aragon.track");
        let (_, track, _) = load(saved.clone()).unwrap();
        let palette = vec![[90; 3]; 256];
        let colors = [[255, 110, 26], [1, 2, 3]];
        let clean = prepare(Launch {
            car: doc.cars[1].clone(),
            palette: palette.clone(),
            colors,
            track: Ok(saved.clone()),
            directory: directory.clone(),
        })
        .unwrap();
        assert_eq!(clean.track, saved, "a saved track is driven in place");
        assert_eq!(clean.colors, colors);
        let written = pack::read(&std::fs::read(&clean.car).unwrap()).unwrap();
        assert_eq!(written.cars.len(), 1);
        assert_eq!(written.cars[0].record, doc.cars[1].record);
        let unsaved = prepare(Launch {
            car: doc.cars[0].clone(),
            palette,
            colors,
            track: Err(track.clone()),
            directory: directory.clone(),
        })
        .unwrap();
        assert!(unsaved.track.starts_with(&directory));
        assert!(
            Track::decode(&std::fs::read(&unsaved.track).unwrap())
                .unwrap()
                .same_content(&track)
        );
        std::fs::remove_dir_all(directory).unwrap();
    }
    use reverserally_editor_core::car_editor::{pack, record};

    #[test]
    fn lab_estimates_baseline_and_edited_laps_in_disposable_worlds() {
        let root = std::path::PathBuf::from(env!("GAME_ROOT"));
        let (_, track, _) = load(root.join("assets/tracks/RR/Aragon.track")).unwrap();
        let doc = pack::read(&std::fs::read(root.join("assets/cars/RR/ReverseRally.car")).unwrap())
            .unwrap();
        let baseline = doc.cars[1].record.clone();
        let mut edited = baseline.clone();
        let power = record::Field::Performance(2);
        record::set_field(&mut edited, power, record::field(&baseline, power) * 0.5);
        let mut lab = Lab::default();
        lab.set_track("Surkit".into(), track.clone(), None);
        let key = Key {
            track: lab.track.as_ref().unwrap().serial,
            skill: 100,
            baseline: baseline.clone(),
            edited: edited.clone(),
        };
        let mut worker = Worker::new(true);
        worker.submit(Request {
            document: track,
            drivers: vec![
                driver(BASELINE, &baseline, 100).unwrap(),
                driver(EDITED, &edited, 100).unwrap(),
            ],
        });
        lab.worker = Some(worker);
        lab.running = Some(key);
        let started = std::time::Instant::now();
        while lab.running.is_some() {
            assert!(started.elapsed().as_secs() < 600, "lab estimate timed out");
            std::thread::sleep(std::time::Duration::from_millis(20));
            lab.poll();
        }
        let [Some(Ok(a)), Some(Ok(b))] = lab.results.as_ref().unwrap().1.clone() else {
            panic!("{:?}", lab.results.as_ref().unwrap().1);
        };
        assert!(b > a, "half power should be slower: {a} vs {b}");
    }
}
