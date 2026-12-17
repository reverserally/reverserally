//! What a script reads from the game: menu screen and race setup, race phase
//! and the player car, keyboard focus, saved settings, the editor and its
//! controls. Reads only; it never changes game state.
use super::script::CarPicker;
use bevy::prelude::*;
use serde::Serialize;
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Driver {
    pub(super) name: String,
    pub(super) human: bool,
    pub(super) car: String,
}

/// The keyboard focus: race setup's component, or the Settings dialog's tab
/// while it is open, with the focused row's settings path and value. A row
/// that edits no setting names its control instead, and a focused driver
/// their 1-based roster row.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(super) struct Focus {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) component: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) tab: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) setting: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) value: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) control: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) roster_row: Option<usize>,
}

/// The AI line optimizer's iterations and its best line's gain in seconds.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(not(editor), expect(dead_code, reason = "only the editor fills it in"))]
pub(super) struct Optimizer {
    pub(super) iterations: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) gain: Option<f64>,
}

/// The editor: its mode and view, the document, the layer its tools edit,
/// the status bar and the worker tasks running.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(not(editor), expect(dead_code, reason = "only the editor fills it in"))]
pub(super) struct Editor {
    pub(super) mode: &'static str,
    pub(super) view: &'static str,
    pub(super) document: Option<String>,
    pub(super) layer: Option<&'static str>,
    pub(super) status: String,
    pub(super) tasks: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) optimizer: Option<Optimizer>,
}

/// What a script can wait for or check, read at the start of a frame.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(super) struct State {
    pub(super) screen: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) notice: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) notice_message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) countdown_released: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) paused: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) results_ready: Option<bool>,
    /// A multiplayer race's session has failed; none outside one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) network_failed: Option<bool>,
    /// Why that session failed, for the step report.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) network_error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) grid_distance: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) car_picker: Option<CarPicker>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) tracks: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) drivers: Option<Vec<Driver>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) focus: Option<Focus>,
    /// The race lobby: `Some(None)` in a menu without one, `None` in a race.
    #[serde(skip_serializing_if = "no_lobby")]
    pub(super) lobby: Option<Option<crate::menu::script_view::ScriptLobby>>,
    /// The saved settings a step names, by JSON pointer; none without a
    /// readable settings file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) settings: Option<BTreeMap<String, Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) editor: Option<Editor>,
    /// The labels of the enabled egui controls on screen, when a step names
    /// one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) controls: Option<Vec<String>>,
}

/// Reports leave out the lobby where there is none.
fn no_lobby(lobby: &Option<Option<crate::menu::script_view::ScriptLobby>>) -> bool {
    !matches!(lobby, Some(Some(_)))
}

/// What a step reads beyond the game state: the saved settings it names, from
/// the settings file, and the controls on screen.
#[derive(Clone, Copy)]
pub(super) struct Reads<'a> {
    pub(super) settings_file: Option<&'a Path>,
    pub(super) settings: &'a [&'a str],
    pub(super) controls: bool,
}

impl Reads<'_> {
    #[cfg(test)]
    pub(super) const NONE: Reads<'static> = Reads {
        settings_file: None,
        settings: &[],
        controls: false,
    };

    /// The settings the game would load now, as the file on disk holds them.
    fn settings(self) -> Option<BTreeMap<String, Value>> {
        if self.settings.is_empty() {
            return None;
        }
        let saved = reverserally_engine::settings::read(self.settings_file?)
            .inspect_err(|error| eprintln!("UI script cannot read settings: {error:#}"))
            .ok()?;
        let document = serde_json::to_value(saved).ok()?;
        Some(
            self.settings
                .iter()
                .map(|&pointer| {
                    let value = document.pointer(pointer).cloned().unwrap_or(Value::Null);
                    (pointer.to_owned(), value)
                })
                .collect(),
        )
    }
}

pub(super) fn read_state(world: &World, reads: Reads) -> State {
    let mut state = State {
        settings: reads.settings(),
        ..State::default()
    };
    #[cfg(editor)]
    if reads.controls {
        let controls = super::controls::on_screen(world);
        state.controls = Some(
            controls
                .into_iter()
                .filter(|control| control.enabled)
                .map(|control| control.label)
                .collect(),
        );
    }
    if let Some(sim) = world.get_non_send::<crate::simulation::Simulation>() {
        let flow = world.get_resource::<crate::race_ui::Flow>();
        let phase = flow.map(|flow| flow.phase);
        use crate::race_ui::Phase;
        state.screen = if sim.playback.is_some() {
            "replay"
        } else {
            match phase {
                Some(Phase::Briefing) => "briefing",
                Some(Phase::Countdown) => "countdown",
                Some(Phase::Preparing) => "preparing",
                Some(Phase::Racing) => "racing",
                Some(Phase::Paused) => "paused",
                Some(Phase::Results) => "results",
                None => "loading",
            }
        };
        state.paused = Some(phase == Some(Phase::Paused));
        // The results guard counts from the first results frame; a network
        // race also waits for the host's results to reach every member.
        state.results_ready = Some(
            phase == Some(Phase::Results)
                && flow.is_some_and(|flow| {
                    flow.results_shown
                        .is_some_and(|shown| shown >= flow.results_guard)
                })
                && sim
                    .network
                    .as_ref()
                    .is_none_or(|network| network.results_delivered()),
        );
        state.network_failed = sim.network.as_ref().map(|n| n.error.is_some());
        state.network_error = sim.network.as_ref().and_then(|n| n.error.clone());
        // The player car is the first human slot; its release and position are
        // native observations, not presentation.
        let count = sim.current.count.min(sim.bridge.ai.len());
        if let Some(slot) = (0..count).find(|&slot| !sim.bridge.ai[slot]) {
            // A standing start records release tick 0 before the lights, so
            // the race must have started too: racing, or past its first tick.
            let started = matches!(phase, Some(Phase::Racing | Phase::Results))
                || sim.current.source_tick > 0;
            state.countdown_released = Some(
                started
                    && sim.current.released_at[slot]
                        .is_some_and(|tick| tick <= sim.current.source_tick),
            );
            let start = &sim.initial.cars[slot].values;
            let now = &sim.current.cars[slot].values;
            state.grid_distance = Some(
                (0..3)
                    .map(|axis| (now[axis] - start[axis]).powi(2))
                    .sum::<f64>()
                    .sqrt(),
            );
        }
    } else if let Some(view) = crate::menu::script_view(world) {
        state.screen = view.screen;
        state.notice = view.notice;
        state.notice_message = view.notice_message;
        state.lobby = Some(view.lobby);
        state.car_picker = view.car_picker.map(|(pack, car)| CarPicker {
            pack: Some(pack),
            car,
        });
        state.tracks = Some(view.tracks);
        state.drivers = Some(
            view.drivers
                .into_iter()
                .map(|(name, human, car)| Driver { name, human, car })
                .collect(),
        );
        state.focus = view.focus.map(|focus| Focus {
            component: Some(focus.component.to_owned()),
            setting: focus.setting.map(str::to_owned),
            value: focus.value,
            control: focus.setting.is_none().then_some(focus.control),
            roster_row: focus.roster_row,
            ..default()
        });
    } else {
        state.screen = "loading";
    }
    // The Settings dialog takes the keyboard over the menu or a paused race.
    if let Some(options) = world
        .get_resource::<crate::options::Editor>()
        .filter(|options| options.open)
    {
        let field = options
            .fields()
            .get(options.row)
            .filter(|_| options.row_visible(options.row));
        state.focus = Some(Focus {
            tab: Some(crate::options::TABS[options.tab].0.to_lowercase()),
            setting: field.map(|field| field.pointer.to_owned()),
            value: field.and_then(|field| {
                serde_json::to_value(&options.draft)
                    .ok()?
                    .pointer(field.pointer)
                    .cloned()
            }),
            ..default()
        });
    }
    if world.contains_resource::<reverserally_core::editor_handoff::Session>() {
        state.screen = "editor";
        #[cfg(editor)]
        if let Some(view) = reverserally_editor::editor_ui::script_view::script_view(world) {
            state.editor = Some(Editor {
                mode: view.mode,
                view: view.view,
                document: view.document,
                layer: view.layer,
                status: view.status,
                tasks: view.tasks,
                optimizer: view
                    .optimizer
                    .map(|(iterations, gain)| Optimizer { iterations, gain }),
            });
        }
    }
    if !crate::loading::idle(world) {
        state.screen = "loading";
    }
    if !crate::quit::inactive(world) {
        state.screen = "quit_prompt";
    }
    state
}
