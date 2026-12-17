//! Runs one step after another each frame, records the report and shuts down.
use super::{
    Outcome,
    keys::send,
    script::{Action, Condition, Script, Step},
    state::{Reads, State, read_state},
};
use anyhow::{Context, Result};
use bevy::prelude::*;
use bevy::{
    input::ButtonState,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
};
use serde::Serialize;
use serde_json::json;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// A screenshot normally arrives a frame or two after it is requested.
const SCREENSHOT_TIMEOUT: Duration = Duration::from_secs(20);
/// The normal shutdown saves pending menu edits; stop waiting for it after this.
const EXIT_TIMEOUT: Duration = Duration::from_secs(30);
/// Egui reports a click in the pass after the press; allow a few frames.
#[cfg(editor)]
const CLICK_FRAMES: u32 = 5;

#[derive(Serialize)]
pub(super) struct StepReport {
    pub(super) step: usize,
    pub(super) action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) name: Option<String>,
    pub(super) passed: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) skipped: bool,
    pub(super) frame: u64,
    pub(super) seconds: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) screenshot: Option<String>,
    pub(super) state: State,
}

pub(super) enum Done {
    Passed,
    /// The step's `when` condition did not hold; the mismatch says why.
    Skipped(String),
    Failed(String),
}

pub(super) type Capture = Arc<Mutex<Option<std::result::Result<(), String>>>>;

pub(super) struct PendingShot {
    pub(super) file: String,
    pub(super) started: Instant,
    pub(super) result: Capture,
}

pub(super) enum Phase {
    Running,
    /// Capture the final window, then shut down.
    Finishing {
        passed: bool,
        shot: Option<PendingShot>,
    },
    Exiting {
        since: Instant,
    },
}

#[derive(Resource)]
pub(super) struct Runner {
    pub(super) script: PathBuf,
    pub(super) report: PathBuf,
    /// The game's settings file, which `settings` conditions read.
    pub(super) settings_file: Option<PathBuf>,
    pub(super) steps: Vec<Step>,
    pub(super) index: usize,
    pub(super) started: Instant,
    pub(super) step_started: Option<Instant>,
    /// Taps sent by the current step.
    pub(super) taps: u32,
    pub(super) frame: u64,
    pub(super) held: Vec<(String, KeyCode)>,
    pub(super) shot: Option<PendingShot>,
    pub(super) results: Vec<StepReport>,
    pub(super) phase: Phase,
    pub(super) status: &'static str,
    pub(super) error: Option<String>,
    pub(super) final_screenshot: Option<String>,
    /// A click sent, waiting for egui to report it, and the frames since.
    #[cfg(editor)]
    pub(super) click: Option<(super::controls::Control, u32)>,
}

/// The game exits before the script finished, for example when its window closes.
pub(super) fn interrupted(
    mut exits: MessageReader<AppExit>,
    mut runner: ResMut<Runner>,
    outcome: Res<Outcome>,
) {
    if exits.read().next().is_none() || matches!(runner.phase, Phase::Exiting { .. }) {
        return;
    }
    let message = format!(
        "the game exited during step {} of {}",
        (runner.index + 1).min(runner.steps.len()),
        runner.steps.len()
    );
    runner.status = "failed";
    runner.error.get_or_insert(message.clone());
    runner.phase = Phase::Exiting {
        since: Instant::now(),
    };
    let error = runner.error.clone().unwrap_or(message);
    eprintln!("UI script failed: {error}");
    if let Err(error) = runner.write_report() {
        eprintln!("Cannot write UI report: {error:#}");
    }
    *outcome.0.lock().unwrap() = Some(Err(error));
}

pub(super) fn step(world: &mut World) {
    // The script runs behind other windows, so the game must see a focused
    // window. Set `focused` without marking the window changed. This relies
    // on bevy_winit 0.19: winit writes `focused` between frames, and
    // `changed_windows` (Last) calls `focus_window()` only when a changed
    // window's `focused` turns true against its cached copy. The cache starts
    // focused and only ever sees `true` here, so Bevy never asks the OS for
    // focus. Recheck on a Bevy upgrade: run a script behind another window
    // and confirm the game does not take focus back.
    let mut windows = world.query::<(Entity, &mut Window)>();
    let mut target = None;
    for (entity, mut window) in windows.iter_mut(world) {
        target.get_or_insert(entity);
        if !window.focused {
            window.bypass_change_detection().focused = true;
        }
    }
    let Some(window) = target else {
        return;
    };
    #[cfg(editor)]
    super::controls::enable(world);
    world.resource_scope(|world, mut runner: Mut<Runner>| {
        runner.frame += 1;
        runner.advance(world, window);
    });
}

impl Runner {
    pub(super) fn new(
        script: PathBuf,
        report: PathBuf,
        settings_file: Option<PathBuf>,
        parsed: Script,
    ) -> Self {
        Self {
            script,
            report,
            settings_file,
            steps: parsed.steps,
            index: 0,
            started: Instant::now(),
            step_started: None,
            taps: 0,
            frame: 0,
            held: Vec::new(),
            shot: None,
            results: Vec::new(),
            phase: Phase::Running,
            status: "running",
            error: None,
            final_screenshot: None,
            #[cfg(editor)]
            click: None,
        }
    }

    pub(super) fn advance(&mut self, world: &mut World, window: Entity) {
        match &mut self.phase {
            Phase::Running => (),
            Phase::Finishing { passed, shot } => {
                let passed = *passed;
                if let Some(pending) = shot {
                    let result = pending.result.lock().unwrap().clone();
                    match result {
                        None if pending.started.elapsed() < SCREENSHOT_TIMEOUT => return,
                        Some(Ok(())) => self.final_screenshot = Some(pending.file.clone()),
                        Some(Err(error)) => eprintln!("UI script final screenshot failed: {error}"),
                        None => eprintln!("UI script final screenshot timed out"),
                    }
                }
                self.status = if passed { "passed" } else { "failed" };
                if let Err(error) = self.write_report() {
                    eprintln!("Cannot write UI report: {error:#}");
                    self.error
                        .get_or_insert(format!("cannot write the report: {error:#}"));
                    self.status = "failed";
                }
                let result = match (&self.error, self.status) {
                    (None, "passed") => Ok(()),
                    (error, _) => Err(error.clone().unwrap_or_else(|| "failed".into())),
                };
                match &result {
                    Ok(()) => println!(
                        "UI script passed {} steps in {:.1} s",
                        self.steps.len(),
                        self.started.elapsed().as_secs_f64()
                    ),
                    Err(error) => eprintln!("UI script failed: {error}"),
                }
                *world.resource::<Outcome>().0.lock().unwrap() = Some(result);
                self.phase = Phase::Exiting {
                    since: Instant::now(),
                };
                // Leave through the normal shutdown so pending menu saves finish.
                world.init_resource::<crate::quit::Prompt>();
                world.resource_mut::<crate::quit::Prompt>().confirm();
                return;
            }
            Phase::Exiting { since } => {
                if since.elapsed() > EXIT_TIMEOUT {
                    eprintln!("UI script: the game did not close; stopping it");
                    world.write_message(AppExit::error());
                    self.phase = Phase::Exiting {
                        since: Instant::now(),
                    };
                }
                return;
            }
        }
        while self.index < self.steps.len() {
            let starting = self.step_started.is_none();
            let started = *self.step_started.get_or_insert_with(Instant::now);
            let step = self.steps[self.index].clone();
            if starting
                && let Some(condition) = &step.when
                && let Err(mismatch) = condition.check(&self.state(world, &[condition]))
            {
                self.record(world, &step, Done::Skipped(mismatch), None, started);
                self.index += 1;
                self.step_started = None;
                continue;
            }
            let mut screenshot = None;
            let mut sent = false;
            let failure = step.fail_when.iter().find_map(|condition| {
                let state = self.state(world, &[condition]);
                condition.check(&state).is_ok().then(|| {
                    let mut failure = format!("stopped: {} holds", condition.describe());
                    if condition.network_failed == Some(true)
                        && let Some(error) = state.network_error
                    {
                        failure.push_str(&format!(" ({error})"));
                    }
                    failure
                })
            });
            let result = if let Some(failure) = failure {
                Some(Err(failure))
            } else {
                match &step.action {
                    Action::Tap(keys, until) => {
                        // A repeated tap checks before each tap, so it sees the
                        // previous tap's effect and stops as soon as it holds.
                        let mismatch = until.as_ref().map(|(condition, _)| {
                            condition.check(&self.state(world, &[condition]))
                        });
                        match (mismatch, until) {
                            (Some(Ok(())), _) => Some(Ok(())),
                            (Some(Err(mismatch)), Some((_, most))) if self.taps >= *most => Some(
                                Err(format!("still not holding after {most} taps: {mismatch}")),
                            ),
                            (mismatch, _) => {
                                let shift = self.shift_held();
                                for (_, code) in &keys.0 {
                                    send(world, window, *code, ButtonState::Pressed, shift);
                                }
                                for (_, code) in keys.0.iter().rev() {
                                    send(world, window, *code, ButtonState::Released, shift);
                                }
                                self.taps += 1;
                                sent = true;
                                if mismatch.is_some() {
                                    return;
                                }
                                Some(Ok(()))
                            }
                        }
                    }
                    Action::Press(keys) => {
                        for (name, code) in &keys.0 {
                            let shift = self.shift_held();
                            send(world, window, *code, ButtonState::Pressed, shift);
                            self.held.push((name.clone(), *code));
                        }
                        Some(Ok(()))
                    }
                    Action::Release(keys) => {
                        for (_, code) in &keys.0 {
                            self.held.retain(|(_, held)| held != code);
                            let shift = self.shift_held();
                            send(world, window, *code, ButtonState::Released, shift);
                        }
                        Some(Ok(()))
                    }
                    Action::Wait(condition, timeout) => {
                        match condition.check(&self.state(world, &[condition])) {
                            Ok(()) => Some(Ok(())),
                            Err(_) if started.elapsed().as_secs_f64() < *timeout => None,
                            Err(mismatch) => {
                                Some(Err(format!("timed out after {timeout} s: {mismatch}")))
                            }
                        }
                    }
                    Action::Check(condition) => {
                        Some(condition.check(&self.state(world, &[condition])))
                    }
                    Action::Screenshot(name) => {
                        let file = format!("{:02}-{name}.png", self.index + 1);
                        screenshot = Some(file.clone());
                        self.capture(world, file)
                    }
                    Action::Click(label) => self.click(world, label),
                }
            };
            let Some(result) = result else {
                return;
            };
            let passed = result.is_ok();
            let done = match result {
                Ok(()) => Done::Passed,
                Err(error) => Done::Failed(error),
            };
            self.record(world, &step, done, screenshot, started);
            self.taps = 0;
            self.index += 1;
            self.step_started = None;
            if !passed {
                self.finish(world, false);
                return;
            }
            // A key step takes effect in this frame; later steps start next frame.
            if sent || matches!(step.action, Action::Press(_) | Action::Release(_)) {
                break;
            }
        }
        if self.index == self.steps.len() {
            self.finish(world, true);
        }
    }

    /// The game state, with the saved settings and controls `conditions` read.
    pub(super) fn state(&self, world: &World, conditions: &[&Condition]) -> State {
        let settings: Vec<&str> = conditions
            .iter()
            .flat_map(|condition| condition.setting_pointers())
            .collect();
        read_state(
            world,
            Reads {
                settings_file: self.settings_file.as_deref(),
                settings: &settings,
                controls: conditions.iter().any(|c| c.reads_controls()),
            },
        )
    }

    /// Press the control labelled `label`, then pass once egui reports the
    /// click. None while waiting for the report.
    #[cfg(editor)]
    pub(super) fn click(
        &mut self,
        world: &mut World,
        label: &str,
    ) -> Option<std::result::Result<(), String>> {
        use super::controls;
        let Some((control, frames)) = self.click.take() else {
            return match controls::find(world, label) {
                Err(error) => Some(Err(error)),
                Ok(control) => {
                    controls::press(world, &control);
                    self.click = Some((control, 0));
                    None
                }
            };
        };
        let clicked = controls::clicked(world, control.context);
        if !clicked.iter().any(|l| l == label) && frames + 1 < CLICK_FRAMES {
            self.click = Some((control, frames + 1));
            return None;
        }
        controls::leave(world, control.context);
        if clicked.iter().any(|l| l == label) {
            return Some(Ok(()));
        }
        let at = format!("({:.0}, {:.0})", control.center.x, control.center.y);
        Some(Err(match clicked.first() {
            Some(other) => format!("the click at {at} pressed {other:?} instead"),
            None => format!("the click at {at} pressed nothing; is a dialog over it?"),
        }))
    }

    /// Without the editor no window draws egui controls.
    #[cfg(not(editor))]
    pub(super) fn click(
        &mut self,
        _: &mut World,
        _: &str,
    ) -> Option<std::result::Result<(), String>> {
        Some(Err("this build has no egui controls to click".into()))
    }

    pub(super) fn shift_held(&self) -> bool {
        self.held
            .iter()
            .any(|(_, code)| matches!(code, KeyCode::ShiftLeft | KeyCode::ShiftRight))
    }

    /// Ok once the screenshot is saved; None while it is pending.
    pub(super) fn capture(
        &mut self,
        world: &mut World,
        file: String,
    ) -> Option<std::result::Result<(), String>> {
        if self.shot.is_none() {
            self.shot = Some(self.request_screenshot(world, file));
            return None;
        }
        let pending = self.shot.as_ref()?;
        let result = pending.result.lock().unwrap().clone();
        let result = match result {
            Some(result) => result,
            None if pending.started.elapsed() < SCREENSHOT_TIMEOUT => return None,
            None => Err(format!(
                "screenshot timed out after {} s",
                SCREENSHOT_TIMEOUT.as_secs()
            )),
        };
        self.shot = None;
        Some(result)
    }

    pub(super) fn request_screenshot(&self, world: &mut World, file: String) -> PendingShot {
        let result: Capture = Arc::default();
        let path = self.report.join(&file);
        let sink = result.clone();
        world.spawn(Screenshot::primary_window()).observe(
            move |captured: On<ScreenshotCaptured>| {
                let saved = captured
                    .image
                    .clone()
                    .try_into_dynamic()
                    .map_err(|error| format!("{error:?}"))
                    .and_then(|image| {
                        // Alpha holds HDR brightness; drop it as Bevy's own saver does.
                        image
                            .to_rgb8()
                            .save_with_format(&path, image::ImageFormat::Png)
                            .map_err(|error| format!("cannot save {}: {error}", path.display()))
                    });
                *sink.lock().unwrap() = Some(saved);
            },
        );
        PendingShot {
            file,
            started: Instant::now(),
            result,
        }
    }

    pub(super) fn record(
        &mut self,
        world: &World,
        step: &Step,
        result: Done,
        screenshot: Option<String>,
        started: Instant,
    ) {
        let index = self.index + 1;
        let total = self.steps.len();
        let action = step.describe();
        let label = step
            .name
            .as_ref()
            .map_or_else(String::new, |name| format!(" ({name})"));
        let seconds = started.elapsed().as_secs_f64();
        let (passed, skipped, detail) = match result {
            Done::Passed => {
                println!("UI script step {index}/{total} passed: {action}{label} [{seconds:.2} s]");
                (true, false, None)
            }
            Done::Skipped(mismatch) => {
                println!("UI script step {index}/{total} skipped: {action}{label}: {mismatch}");
                (true, true, Some(mismatch))
            }
            Done::Failed(error) => {
                eprintln!("UI script step {index}/{total} failed: {action}{label}: {error}");
                self.error = Some(format!("step {index} ({action}{label}): {error}"));
                (false, false, Some(error))
            }
        };
        self.results.push(StepReport {
            step: index,
            action,
            name: step.name.clone(),
            passed,
            skipped,
            frame: self.frame,
            seconds,
            detail,
            screenshot: screenshot.filter(|file| self.report.join(file).exists()),
            state: self.state(world, &step.conditions()),
        });
        if let Err(error) = self.write_report() {
            eprintln!("Cannot write UI report: {error:#}");
        }
    }

    /// Release held keys, capture the final window and shut down.
    pub(super) fn finish(&mut self, world: &mut World, passed: bool) {
        for (_, code) in std::mem::take(&mut self.held).into_iter().rev() {
            send(
                world,
                Entity::PLACEHOLDER,
                code,
                ButtonState::Released,
                false,
            );
        }
        let shot = self.request_screenshot(world, "final.png".into());
        self.phase = Phase::Finishing {
            passed,
            shot: Some(shot),
        };
    }

    pub(super) fn write_report(&self) -> Result<()> {
        let report = json!({
            "script": self.script,
            "status": self.status,
            "error": self.error,
            "steps_total": self.steps.len(),
            "frames": self.frame,
            "seconds": self.started.elapsed().as_secs_f64(),
            "final_screenshot": self.final_screenshot,
            "steps": self.results,
        });
        let path = self.report.join("report.json");
        let partial = self.report.join("report.json.partial");
        std::fs::write(&partial, serde_json::to_vec_pretty(&report)?)
            .and_then(|()| std::fs::rename(&partial, &path))
            .with_context(|| format!("Write {}", path.display()))
    }
}
