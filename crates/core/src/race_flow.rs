//! Race phase and flow state shared across core, race-ui, render, audio and menu touch scrolling.
use crate::simulation::Simulation;
use bevy::prelude::*;
use std::{
    path::PathBuf,
    sync::{
        Mutex,
        mpsc::{Receiver, TryRecvError},
    },
};

/// System set ordering menu/touch scrolling before race and replay button handlers.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct TouchScrollSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Briefing,
    Countdown,
    Preparing,
    Racing,
    Paused,
    Results,
}

impl Phase {
    pub fn pre_race(self) -> bool {
        matches!(self, Self::Briefing | Self::Countdown | Self::Preparing)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandingsView {
    Race,
    Championship,
    Points,
    Rounds,
}

impl StandingsView {
    pub fn season(self) -> bool {
        self != Self::Race
    }
}

/// What the standings screen shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandingsState {
    pub view: StandingsView,
    /// Roster index of the selected driver.
    pub selected: usize,
    /// The selected driver's details replace the table.
    pub detail: bool,
    /// Pages back from the newest laps or rounds in details, and from the
    /// window ending at the current round in the round table.
    pub back: usize,
}

impl StandingsState {
    pub fn new(selected: usize) -> Self {
        Self {
            view: StandingsView::Race,
            selected,
            detail: false,
            back: 0,
        }
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start,
    Resume,
    RequestRestart,
    RequestLeave,
    RequestEndSession,
    RequestEndSeason,
    ConfirmDecision,
    CancelDecision,
    Restart,
    Continue,
    Leave,
    Options,
    OpenReplay,
    OpenRewind,
    SaveReplay,
    ConfirmSave,
    CancelSave,
    RaceResults,
    EndSession,
    EndSeason,
    PreviousDrivers,
    NextDrivers,
    OpenStandings,
    /// Leaves a driver's details, or the standings for the pause menu.
    CloseStandings,
    StandingsView(StandingsView),
    /// Opens a driver's details.
    StandingsDriver(usize),
    /// A page of drivers forward or back.
    StandingsDrivers(bool),
    /// The next or previous driver.
    StandingsStep(bool),
    /// Later or earlier laps and rounds.
    StandingsShift(bool),
    /// Adds the current race to the season standings, or shows them before it.
    StandingsCountRace(bool),
    /// Touch's Confirm while racing: skips a wait, or cancels the skip
    /// under way.
    #[cfg(feature = "android-spike")]
    SkipWait,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResultsPage {
    #[default]
    Race,
    Season,
}

pub struct SaveDialog {
    pub name: String,
    pub status: String,
    pub select_all: bool,
    pub pending: Option<Mutex<Receiver<anyhow::Result<()>>>>,
    pub saved_name: String,
}

pub struct OpeningReplay {
    pub pending: Mutex<Receiver<anyhow::Result<Simulation>>>,
}

#[derive(Resource)]
pub struct Flow {
    pub race_skip: Option<crate::simulation::RaceSkip>,
    pub android_app: bool,
    pub phase: Phase,
    pub action: Option<Action>,
    pub replay_directory: PathBuf,
    pub save_dialog: Option<SaveDialog>,
    /// The standings screen over the pause menu or the results.
    pub standings: Option<StandingsState>,
    /// The season standings add the current race. Kept while the session
    /// runs, so the standings reopen as they were left.
    pub standings_count_race: bool,
    /// The session action to perform after explicit confirmation.
    pub confirmation: Option<Action>,
    pub pause_enabled: bool,
    pub network_pause: bool,
    pub replay_status: String,
    pub opening_replay: Option<OpeningReplay>,
    pub points: reverserally_engine::settings::Points,
    /// Roster index the captured scoring puts on pole.
    pub pole: Option<usize>,
    pub results_page: ResultsPage,
    pub driver_page: usize,
    pub paused_from: Phase,
    pub interactive: bool,
    pub remaining: f64,
    pub pause_cursor: usize,
    pub start_hold: crate::input::StartHold,
    /// Seconds since the results opened or Continue turned their page.
    pub results_shown: Option<f64>,
    /// [RESULTS_GUARD], or none in tests unless they opt in, so they can
    /// press Continue on the first results frame.
    pub results_guard: f64,
}

/// Original: cues every 70 updates at 10 ms per update.
pub const LIGHT_INTERVAL: f64 = 0.7;
pub const COUNTDOWN_DURATION: f64 = 3. * LIGHT_INTERVAL;
/// Seconds results stay before Continue acts, so a press meant for the race
/// or the previous page cannot skip them unseen.
pub const RESULTS_GUARD: f64 = 1.5;

impl Flow {
    /// Advances the time the results have been on screen by `elapsed`
    /// seconds, and reports whether Continue may act yet.
    pub fn results_ready(&mut self, elapsed: f64) -> bool {
        if self.phase != Phase::Results {
            self.results_shown = None;
            return true;
        }
        let shown = self.results_shown.map_or(0., |seconds| seconds + elapsed);
        self.results_shown = Some(shown);
        shown >= self.results_guard
    }

    /// Continue turned to the next results page: hold it like new results.
    pub fn restart_results_guard(&mut self) {
        self.results_shown = Some(0.);
    }

    pub fn guard_results(&mut self) {
        self.results_guard = RESULTS_GUARD;
        self.results_shown = None;
    }

    pub fn age_results(&mut self) {
        self.results_shown = Some(self.results_guard);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn lan_phase(&mut self, phase: reverserally_net::lan::Phase, countdown_ms: u64) {
        use reverserally_net::lan::Phase as Lan;
        self.phase = match phase {
            Lan::Waiting | Lan::Ready => Phase::Briefing,
            Lan::Countdown => Phase::Countdown,
            Lan::Racing => Phase::Racing,
            Lan::Results => Phase::Results,
        };
        self.remaining = countdown_ms as f64 / 1000.;
        self.pause_enabled = true;
        self.network_pause = true;
    }

    pub fn new(interactive: bool) -> Self {
        Self {
            android_app: false,
            phase: if interactive {
                Phase::Briefing
            } else {
                Phase::Racing
            },
            interactive,
            remaining: COUNTDOWN_DURATION,
            start_hold: crate::input::StartHold::default(),
            action: None,
            replay_directory: PathBuf::from("replays"),
            save_dialog: None,
            standings: None,
            standings_count_race: true,
            confirmation: None,
            pause_enabled: interactive,
            network_pause: false,
            race_skip: None,
            replay_status: String::new(),
            opening_replay: None,
            pause_cursor: 0,
            points: Default::default(),
            pole: None,
            results_page: ResultsPage::Race,
            driver_page: 0,
            paused_from: Phase::Racing,
            results_shown: None,
            results_guard: if reverserally_engine::test_mode::enabled() {
                0.
            } else {
                RESULTS_GUARD
            },
        }
    }

    pub fn reset(&mut self) {
        let android_app = self.android_app;
        let directory = self.replay_directory.clone();
        let points = self.points;
        let pole = self.pole;
        let pause_enabled = self.pause_enabled;
        *self = Self::new(self.interactive);
        self.android_app = android_app;
        self.pause_enabled = pause_enabled;
        self.replay_directory = directory;
        self.points = points;
        self.pole = pole;
    }

    pub fn save_action(&mut self, action: Option<Action>, sim: &mut Simulation) {
        if matches!(action, Some(Action::SaveReplay)) && self.save_dialog.is_none() {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            self.save_dialog = Some(SaveDialog {
                name: format!("race-{stamp}"),
                status: String::new(),
                select_all: true,
                pending: None,
                saved_name: String::new(),
            });
            return;
        }
        let Some(dialog) = &mut self.save_dialog else {
            return;
        };
        if let Some(pending) = &mut dialog.pending {
            match pending.get_mut().unwrap().try_recv() {
                Ok(result) => {
                    dialog.pending = None;
                    dialog.status = match result {
                        Ok(()) => format!("Saved: {}", dialog.saved_name),
                        Err(error) => format!("Could not save: {error:#}"),
                    };
                }
                Err(TryRecvError::Disconnected) => {
                    dialog.pending = None;
                    dialog.status = "Replay writer stopped before saving.".into();
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if dialog.pending.is_some() {
            return;
        }
        if matches!(action, Some(Action::CancelSave)) {
            self.save_dialog = None;
        } else if matches!(action, Some(Action::ConfirmSave)) {
            let result =
                reverserally_engine::recording::named_path(&self.replay_directory, &dialog.name)
                    .and_then(|path| {
                        dialog.saved_name = path
                            .file_name()
                            .expect("named_path ends in the validated file name")
                            .to_string_lossy()
                            .into_owned();
                        sim.save_replay(&path)
                    });
            match result {
                Ok(pending) => {
                    dialog.pending = Some(Mutex::new(pending));
                    dialog.status = "Saving replay…".into();
                }
                Err(error) => dialog.status = format!("Could not save: {error:#}"),
            }
        }
    }

    /// Freeze driving while the worker pins the recording and prepares its viewer.
    pub fn replay_action(&mut self, action: Option<Action>, sim: &mut Simulation) -> bool {
        if matches!(action, Some(Action::OpenReplay)) && self.opening_replay.is_none() {
            let result = sim.prepare_race_replay().map(|pending| OpeningReplay {
                pending: Mutex::new(pending),
            });
            match result {
                Ok(opening) => {
                    self.opening_replay = Some(opening);
                    self.replay_status = "Opening replay…".into();
                }
                Err(error) => self.replay_status = format!("Could not open replay: {error:#}"),
            }
            return true;
        }
        let Some(opening) = &mut self.opening_replay else {
            return false;
        };
        let result = match opening.pending.get_mut().unwrap().try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!("Replay writer stopped")),
        };
        self.opening_replay.take();
        self.replay_status = match result.and_then(|viewer| sim.install_race_replay(viewer)) {
            Ok(()) => String::new(),
            Err(error) => format!("Could not open replay: {error:#}"),
        };
        true
    }

    pub fn pause(&mut self) -> bool {
        if self.pause_enabled
            && matches!(
                self.phase,
                Phase::Briefing
                    | Phase::Racing
                    | Phase::Countdown
                    | Phase::Preparing
                    | Phase::Results
            )
        {
            self.paused_from = self.phase;
            self.phase = Phase::Paused;
            self.pause_cursor = 0;
            self.standings = None;
            true
        } else {
            false
        }
    }

    /// The standings cover the pause menu or the results.
    pub fn standings_open(&self) -> bool {
        self.standings.is_some() && matches!(self.phase, Phase::Paused | Phase::Results)
    }

    /// The phase under the pause menu, or the active phase.
    pub fn unpaused_phase(&self) -> Phase {
        if self.phase == Phase::Paused {
            self.paused_from
        } else {
            self.phase
        }
    }

    /// Returns true on the GO transition. No simulation time is consumed here.
    /// Unattended (see `ViewState::attended`), the lights hold.
    pub fn update(&mut self, elapsed: f64, attended: bool, start: bool) -> bool {
        self.update_ready(elapsed, attended, start, true)
    }

    pub fn begin_resume(&mut self) {
        self.paused_from = Phase::Racing;
        self.pause_cursor = 0;
        self.phase = Phase::Countdown;
        self.remaining = COUNTDOWN_DURATION;
        self.start_hold.restart_clock();
    }

    /// Preserve the normal lights; slow preparation resumes immediately once ready.
    pub fn update_ready(&mut self, elapsed: f64, attended: bool, start: bool, ready: bool) -> bool {
        if !attended {
            return false;
        }
        match self.phase {
            Phase::Paused if start && !self.interactive => {
                self.phase = Phase::Racing;
                return true;
            }
            Phase::Paused
                if start && matches!(self.paused_from, Phase::Briefing | Phase::Results) =>
            {
                self.phase = self.paused_from;
            }
            Phase::Briefing | Phase::Paused if start => {
                self.phase = Phase::Countdown;
                self.remaining = COUNTDOWN_DURATION;
                self.start_hold.restart_clock();
            }
            Phase::Countdown => {
                self.remaining = (self.remaining - elapsed.max(0.)).max(0.);
                if self.remaining < 1e-9 {
                    self.phase = if ready {
                        Phase::Racing
                    } else {
                        Phase::Preparing
                    };
                    return ready;
                }
            }
            Phase::Preparing if ready => {
                self.phase = Phase::Racing;
                return true;
            }
            _ => {}
        }
        false
    }

    pub fn update_inputs(
        &mut self,
        elapsed: f64,
        attended: bool,
        start: bool,
        held: crate::bridge::InputFrame,
    ) -> bool {
        let countdown = self.phase == Phase::Countdown;
        let started = self.update(elapsed, attended, start);
        if attended && (countdown || self.phase == Phase::Countdown) {
            self.start_hold
                .observe(COUNTDOWN_DURATION - self.remaining, held);
        }
        started
    }

    pub fn lit_lights(&self) -> u32 {
        if self.phase == Phase::Countdown {
            // Match boundary transitions despite accumulated frame-time rounding.
            let elapsed = COUNTDOWN_DURATION - self.remaining;
            1 + ((elapsed + 1e-9) / LIGHT_INTERVAL).floor().clamp(0., 2.) as u32
        } else {
            0
        }
    }

    pub fn blocking(&self) -> bool {
        matches!(
            self.phase,
            Phase::Briefing | Phase::Countdown | Phase::Preparing | Phase::Paused
        )
    }
}
