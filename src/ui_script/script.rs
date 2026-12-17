//! The script format: steps, key names and the conditions waits and checks compare.
use super::state::State;
use anyhow::{Context, Result, bail, ensure};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// A wait without its own timeout, unless the script sets another default.
const DEFAULT_TIMEOUT: f64 = 30.;
/// A tap repeated until a condition holds gives up after this many taps.
const DEFAULT_MAX_TAPS: u32 = 50;

/// Names `screen` takes: menu screens, race phases and the overlays that
/// replace them.
const SCREENS: [&str; 15] = [
    "loading",
    "quit_prompt",
    "editor",
    "home",
    "race_setup",
    "seasons",
    "multiplayer",
    "lobby",
    "briefing",
    "countdown",
    "preparing",
    "racing",
    "paused",
    "results",
    "replay",
];

/// Lobby member places, as `state` names them.
const MEMBER_STATES: [&str; 4] = ["ready", "not_ready", "reserved", "incompatible"];

/// Editor worker tasks, as `tasks` names them.
const TASKS: [&str; 4] = ["file", "gr1_import", "optimizer", "simulation"];

/// Race setup's components, as `focus` names them.
const COMPONENTS: [&str; 11] = [
    "format",
    "track",
    "drivers",
    "ai",
    "settings",
    "rules",
    "conditions",
    "season",
    "display",
    "calendar",
    "round",
];

#[derive(Clone, Debug)]
pub(super) struct Keys(pub(super) Vec<(String, KeyCode)>);

impl Keys {
    pub(super) fn parse(value: &Value) -> Result<Self> {
        let names: Vec<String> = match value {
            Value::String(name) => vec![name.clone()],
            Value::Array(_) => serde_json::from_value(value.clone())
                .context("Expected a key name or a list of key names")?,
            _ => bail!("Expected a key name or a list of key names"),
        };
        ensure!(!names.is_empty(), "Expected at least one key");
        let keys = names
            .into_iter()
            .map(|name| {
                let code = crate::input::physical_key(&name).with_context(|| {
                    format!("Unknown key {name:?}; use names such as Enter, ArrowUp or KeyW")
                })?;
                Ok((name, code))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self(keys))
    }
    pub(super) fn names(&self) -> String {
        self.0
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>()
            .join("+")
    }
}

/// Distance bounds in world units.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Range {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) at_least: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) at_most: Option<f64>,
}

/// The open car picker's highlighted pack and, once a pack is open, car.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CarPicker {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) pack: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) car: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DriverMatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) human: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) car: Option<String>,
}

/// The focused component or Settings tab, the row by its settings path, race
/// setup's focused control and a focused driver's roster row.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FocusMatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) component: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) tab: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) setting: Option<String>,
    /// `OpenCars(1)` names one control; `OpenCars` any driver's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) control: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) roster_row: Option<usize>,
}

impl FocusMatch {
    fn holds(&self, focus: &super::state::Focus) -> bool {
        let control = self.control.as_ref().is_none_or(|wanted| {
            focus.control.as_ref().is_some_and(|actual| {
                actual == wanted
                    || (!wanted.contains('(')
                        && actual
                            .split_once('(')
                            .is_some_and(|(name, _)| name == wanted))
            })
        });
        control
            && self
                .roster_row
                .is_none_or(|row| focus.roster_row == Some(row))
            && [
                (&self.component, &focus.component),
                (&self.tab, &focus.tab),
                (&self.setting, &focus.setting),
            ]
            .into_iter()
            .all(|(wanted, actual)| wanted.is_none() || wanted == actual)
    }
}

/// The AI line optimizer's progress: iterations and the seconds its best line
/// gains summed over the cars.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OptimizerMatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) iterations: Option<Range>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) gain: Option<Range>,
}

/// The editor's mode, view, document, layer, status bar, running tasks and
/// optimizer progress.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EditorMatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) view: Option<String>,
    /// The document's file name, or null for none.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) document: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) layer: Option<String>,
    /// Text the status bar contains.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) status_contains: Option<String>,
    /// Every running worker task, in any order; empty when idle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) tasks: Option<Vec<String>>,
    /// The running optimizer's progress, or null when none runs.
    #[serde(
        default,
        deserialize_with = "present_optimizer",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) optimizer: Option<Option<OptimizerMatch>>,
}

/// A lobby member's place, as `members` lists them.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MemberMatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) car: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) ready: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) you: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) host: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) profile: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) current: Option<bool>,
}

/// The race lobby: this machine's role and vote, what it can do now, the
/// shared setup and every member's place.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LobbyMatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) connected: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) verified: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) editing: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) starting: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) can_ready: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) ready: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) can_start: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) can_choose_car: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) invitation: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) track: Option<String>,
    /// Text the lobby's status line contains.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) message_contains: Option<String>,
    /// Every member's place, in grid order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) members: Option<Vec<MemberMatch>>,
}

impl LobbyMatch {
    /// The first value that differs from `lobby`, by name.
    fn mismatch(&self, lobby: &crate::menu::script_view::ScriptLobby) -> Option<&'static str> {
        let text = |wanted: &Option<String>, actual: Option<&str>| {
            wanted.as_ref().is_some_and(|w| Some(w.as_str()) != actual)
        };
        if text(&self.role, Some(lobby.role)) {
            return Some("role");
        }
        if text(&self.track, lobby.track.as_deref()) {
            return Some("track");
        }
        for (name, wanted, actual) in [
            ("connected", self.connected, lobby.connected),
            ("verified", self.verified, lobby.verified),
            ("editing", self.editing, lobby.editing),
            ("starting", self.starting, lobby.starting),
            ("can_ready", self.can_ready, lobby.can_ready),
            ("ready", self.ready, lobby.ready),
            ("can_start", self.can_start, lobby.can_start),
            ("can_choose_car", self.can_choose_car, lobby.can_choose_car),
            ("invitation", self.invitation, lobby.invitation),
        ] {
            if wanted.is_some_and(|wanted| wanted != actual) {
                return Some(name);
            }
        }
        if self
            .message_contains
            .as_ref()
            .is_some_and(|text| !lobby.message.contains(text.as_str()))
        {
            return Some("message");
        }
        if let Some(members) = &self.members {
            let matches = members.len() == lobby.members.len()
                && members.iter().zip(&lobby.members).all(|(wanted, member)| {
                    wanted.name.as_ref().is_none_or(|name| *name == member.name)
                        && wanted.car.as_ref().is_none_or(|car| *car == member.car)
                        && wanted.ready.is_none_or(|ready| ready == member.ready)
                        && wanted
                            .state
                            .as_ref()
                            .is_none_or(|state| state == member.state)
                        && wanted.you.is_none_or(|you| you == member.you)
                        && wanted.host.is_none_or(|host| host == member.host)
                        && wanted
                            .profile
                            .is_none_or(|profile| profile == member.profile)
                        && wanted
                            .current
                            .is_none_or(|current| current == member.current)
                });
            if !matches {
                return Some("members");
            }
        }
        None
    }
}

pub(super) fn present_lobby<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Option<LobbyMatch>>, D::Error> {
    Option::<LobbyMatch>::deserialize(deserializer).map(Some)
}

pub(super) fn present_optimizer<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Option<OptimizerMatch>>, D::Error> {
    Option::<OptimizerMatch>::deserialize(deserializer).map(Some)
}

fn check_range(name: &str, range: &Range) -> Result<()> {
    ensure!(
        range.at_least.is_some() || range.at_most.is_some(),
        "{name} needs at_least or at_most"
    );
    ensure!(
        range
            .at_least
            .into_iter()
            .chain(range.at_most)
            .all(f64::is_finite),
        "{name} bounds must be finite"
    );
    Ok(())
}

impl Range {
    fn holds(&self, value: f64) -> bool {
        self.at_least.is_none_or(|min| value >= min) && self.at_most.is_none_or(|max| value <= max)
    }
}

/// A settings path that the bundled defaults hold.
fn known_setting(pointer: &str) -> Result<()> {
    let defaults = reverserally_engine::settings::default_value()?;
    ensure!(
        pointer.starts_with('/') && defaults.pointer(pointer).is_some(),
        "Unknown setting {pointer:?}; use a JSON pointer such as /game/race_laps"
    );
    Ok(())
}

/// JSON values compare as written, except that numbers compare by value:
/// 2 matches 2.0.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        _ => a == b,
    }
}

pub(super) fn present_picker<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Option<CarPicker>>, D::Error> {
    Option::<CarPicker>::deserialize(deserializer).map(Some)
}

pub(super) fn present<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(deserializer).map(Some)
}

/// Every named value must hold. A value the current screen lacks, such as the
/// grid distance in a menu, does not hold.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Condition {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) screen: Option<String>,
    /// The front menu notice's title, or null for none.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) notice: Option<Option<String>>,
    /// Text the front menu notice's message contains.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) notice_contains: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) countdown_released: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) paused: Option<bool>,
    /// Continue on the results acts now: they have been shown long enough
    /// and, over a network, the host's results are acknowledged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) results_ready: Option<bool>,
    /// A multiplayer race's session has failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) network_failed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) grid_distance: Option<Range>,
    /// The open car picker's cursor, or null for a closed picker.
    #[serde(
        default,
        deserialize_with = "present_picker",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) car_picker: Option<Option<CarPicker>>,
    /// Race setup's selected tracks, in order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) tracks: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) drivers: Option<Vec<DriverMatch>>,
    /// Race setup's or the Settings dialog's keyboard focus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) focus: Option<FocusMatch>,
    /// Saved settings by JSON pointer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) settings: Option<BTreeMap<String, Value>>,
    /// An enabled egui control with this label is on screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) control: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) editor: Option<EditorMatch>,
    /// The race lobby, or null for none.
    #[serde(
        default,
        deserialize_with = "present_lobby",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) lobby: Option<Option<LobbyMatch>>,
}

impl Condition {
    pub(super) fn parse(value: &Value) -> Result<Self> {
        let condition: Self = serde_json::from_value(value.clone())?;
        ensure!(
            serde_json::to_value(&condition)?
                .as_object()
                .is_some_and(|fields| !fields.is_empty()),
            "Name at least one value to compare"
        );
        if let Some(screen) = &condition.screen {
            ensure!(
                SCREENS.contains(&screen.as_str()),
                "Unknown screen {screen:?}; expected one of {}",
                SCREENS.join(", ")
            );
        }
        if let Some(focus) = &condition.focus {
            ensure!(
                *focus != FocusMatch::default(),
                "focus needs component, tab, setting, control or roster_row"
            );
            ensure!(
                focus.tab.is_none()
                    || (focus.component.is_none()
                        && focus.control.is_none()
                        && focus.roster_row.is_none()),
                "focus names race setup's component, control or roster_row, or the Settings tab, not both"
            );
            if let Some(control) = &focus.control {
                ensure!(
                    !control.trim().is_empty() && !control.contains(char::is_whitespace),
                    "focus control names a control as the report shows it, such as OpenCars(1)"
                );
            }
            ensure!(focus.roster_row != Some(0), "roster_row counts from 1");
            if let Some(component) = &focus.component {
                ensure!(
                    COMPONENTS.contains(&component.as_str()),
                    "Unknown component {component:?}; expected one of {}",
                    COMPONENTS.join(", ")
                );
            }
            if let Some(tab) = &focus.tab {
                let tabs: Vec<_> = crate::options::TABS
                    .iter()
                    .map(|(name, _)| name.to_lowercase())
                    .collect();
                ensure!(
                    tabs.contains(tab),
                    "Unknown Settings tab {tab:?}; expected one of {}",
                    tabs.join(", ")
                );
            }
            if let Some(setting) = &focus.setting {
                known_setting(setting)?;
            }
        }
        if let Some(settings) = &condition.settings {
            ensure!(!settings.is_empty(), "settings needs a JSON pointer");
            for pointer in settings.keys() {
                known_setting(pointer)?;
            }
        }
        if let Some(range) = &condition.grid_distance {
            check_range("grid_distance", range)?;
        }
        if let Some(editor) = &condition.editor {
            ensure!(
                serde_json::to_value(editor)?
                    .as_object()
                    .is_some_and(|fields| !fields.is_empty()),
                "editor needs a value to compare"
            );
            for (name, value, allowed) in [
                ("mode", &editor.mode, &["track", "car"][..]),
                ("view", &editor.view, &["2d", "3d"][..]),
            ] {
                if let Some(value) = value {
                    ensure!(
                        allowed.contains(&value.as_str()),
                        "Unknown editor {name} {value:?}; expected {}",
                        allowed.join(" or ")
                    );
                }
            }
            for task in editor.tasks.iter().flatten() {
                ensure!(
                    TASKS.contains(&task.as_str()),
                    "Unknown task {task:?}; expected one of {}",
                    TASKS.join(", ")
                );
            }
            if let Some(Some(optimizer)) = &editor.optimizer {
                for (name, range) in [
                    ("iterations", &optimizer.iterations),
                    ("gain", &optimizer.gain),
                ] {
                    if let Some(range) = range {
                        check_range(name, range)?;
                    }
                }
            }
        }
        if let Some(label) = &condition.control {
            ensure!(!label.trim().is_empty(), "control needs a label");
        }
        if let Some(Some(lobby)) = &condition.lobby {
            if let Some(role) = &lobby.role {
                ensure!(
                    ["host", "guest"].contains(&role.as_str()),
                    "Unknown lobby role {role:?}; expected host or guest"
                );
            }
            for state in lobby
                .members
                .iter()
                .flatten()
                .filter_map(|m| m.state.as_ref())
            {
                ensure!(
                    MEMBER_STATES.contains(&state.as_str()),
                    "Unknown member state {state:?}; expected one of {}",
                    MEMBER_STATES.join(", ")
                );
            }
        }
        Ok(condition)
    }

    /// The condition reads the egui controls on screen.
    pub(super) fn reads_controls(&self) -> bool {
        self.control.is_some()
    }

    /// The saved settings the condition reads.
    pub(super) fn setting_pointers(&self) -> impl Iterator<Item = &str> {
        self.settings
            .iter()
            .flat_map(|s| s.keys().map(String::as_str))
    }

    pub(super) fn describe(&self) -> String {
        let value = serde_json::to_value(self).unwrap_or_default();
        value
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Ok when every named value holds, otherwise the first mismatch.
    pub(super) fn check(&self, state: &State) -> std::result::Result<(), String> {
        fn unavailable(name: &str, screen: &str) -> String {
            format!("{name} is unavailable on {screen}")
        }
        if let Some(screen) = &self.screen
            && screen != state.screen
        {
            return Err(format!("screen is {}, expected {screen}", state.screen));
        }
        if let Some(notice) = &self.notice
            && *notice != state.notice
        {
            return Err(format!("notice is {:?}, expected {notice:?}", state.notice));
        }
        if let Some(text) = &self.notice_contains
            && !state
                .notice_message
                .as_ref()
                .is_some_and(|message| message.contains(text.as_str()))
        {
            return Err(format!(
                "notice message is {:?}, expected it to contain {text:?}",
                state.notice_message
            ));
        }
        match (&self.lobby, &state.lobby) {
            (None, _) | (Some(None), Some(None)) => (),
            (Some(_), None) => return Err(unavailable("lobby", state.screen)),
            (Some(None), Some(Some(lobby))) => {
                return Err(format!(
                    "lobby is {}, expected none",
                    serde_json::to_string(lobby).unwrap_or_default()
                ));
            }
            (Some(Some(_)), Some(None)) => return Err("there is no lobby".into()),
            (Some(Some(wanted)), Some(Some(lobby))) => {
                if let Some(name) = wanted.mismatch(lobby) {
                    return Err(format!(
                        "lobby {name} differs: lobby is {}, expected {}",
                        serde_json::to_string(lobby).unwrap_or_default(),
                        serde_json::to_string(wanted).unwrap_or_default()
                    ));
                }
            }
        }
        for (name, expected, actual) in [
            (
                "countdown_released",
                self.countdown_released,
                state.countdown_released,
            ),
            ("paused", self.paused, state.paused),
            ("results_ready", self.results_ready, state.results_ready),
            ("network_failed", self.network_failed, state.network_failed),
        ] {
            if let Some(expected) = expected {
                match actual {
                    None => return Err(unavailable(name, state.screen)),
                    Some(actual) if actual != expected => {
                        return Err(format!("{name} is {actual}, expected {expected}"));
                    }
                    Some(_) => (),
                }
            }
        }
        if let Some(range) = &self.grid_distance {
            let Some(distance) = state.grid_distance else {
                return Err(unavailable("grid_distance", state.screen));
            };
            if !range.holds(distance) {
                return Err(format!(
                    "grid_distance is {distance:.2}, expected {}",
                    serde_json::to_string(range).unwrap_or_default()
                ));
            }
        }
        match (&self.car_picker, &state.car_picker) {
            (None, _) | (Some(None), None) => (),
            (Some(None), Some(picker)) => {
                return Err(format!(
                    "car_picker is {}, expected null",
                    serde_json::to_string(picker).unwrap_or_default()
                ));
            }
            (Some(Some(_)), None) => return Err(unavailable("car_picker", state.screen)),
            (Some(Some(wanted)), Some(picker)) => {
                if wanted
                    .pack
                    .as_ref()
                    .is_some_and(|pack| Some(pack) != picker.pack.as_ref())
                    || wanted
                        .car
                        .as_ref()
                        .is_some_and(|car| Some(car) != picker.car.as_ref())
                {
                    return Err(format!(
                        "car_picker is {}, expected {}",
                        serde_json::to_string(picker).unwrap_or_default(),
                        serde_json::to_string(wanted).unwrap_or_default()
                    ));
                }
            }
        }
        if let Some(tracks) = &self.tracks {
            match &state.tracks {
                None => return Err(unavailable("tracks", state.screen)),
                Some(actual) if actual != tracks => {
                    return Err(format!("tracks are {actual:?}, expected {tracks:?}"));
                }
                Some(_) => (),
            }
        }
        if let Some(expected) = &self.drivers {
            let Some(drivers) = &state.drivers else {
                return Err(unavailable("drivers", state.screen));
            };
            let matches = drivers.len() == expected.len()
                && drivers.iter().zip(expected).all(|(driver, wanted)| {
                    wanted.name.as_ref().is_none_or(|name| *name == driver.name)
                        && wanted.human.is_none_or(|human| human == driver.human)
                        && wanted.car.as_ref().is_none_or(|car| *car == driver.car)
                });
            if !matches {
                return Err(format!(
                    "drivers are {}, expected {}",
                    serde_json::to_string(drivers).unwrap_or_default(),
                    serde_json::to_string(expected).unwrap_or_default()
                ));
            }
        }
        if let Some(label) = &self.control {
            let Some(controls) = &state.controls else {
                return Err(unavailable("control", state.screen));
            };
            if !controls.contains(label) {
                return Err(format!(
                    "no enabled control is labelled {label:?}; on screen: {}",
                    if controls.is_empty() {
                        "none".into()
                    } else {
                        serde_json::to_string(controls).unwrap_or_default()
                    }
                ));
            }
        }
        if let Some(wanted) = &self.editor {
            let Some(editor) = &state.editor else {
                return Err(unavailable("editor", state.screen));
            };
            let mismatch = |name: &str| {
                format!(
                    "editor {name} differs: editor is {}, expected {}",
                    serde_json::to_string(editor).unwrap_or_default(),
                    serde_json::to_string(wanted).unwrap_or_default()
                )
            };
            for (name, wanted, actual) in [
                ("mode", &wanted.mode, Some(editor.mode)),
                ("view", &wanted.view, Some(editor.view)),
                ("layer", &wanted.layer, editor.layer),
            ] {
                if wanted.as_ref().is_some_and(|w| Some(w.as_str()) != actual) {
                    return Err(mismatch(name));
                }
            }
            if wanted
                .document
                .as_ref()
                .is_some_and(|document| *document != editor.document)
            {
                return Err(mismatch("document"));
            }
            if wanted
                .status_contains
                .as_ref()
                .is_some_and(|text| !editor.status.contains(text.as_str()))
            {
                return Err(mismatch("status"));
            }
            if let Some(tasks) = &wanted.tasks {
                let mut wanted: Vec<_> = tasks.iter().map(String::as_str).collect();
                let mut actual = editor.tasks.clone();
                wanted.sort_unstable();
                actual.sort_unstable();
                if wanted != actual {
                    return Err(mismatch("tasks"));
                }
            }
            match (&wanted.optimizer, &editor.optimizer) {
                (None, _) | (Some(None), None) => (),
                (Some(None), Some(_)) | (Some(Some(_)), None) => {
                    return Err(mismatch("optimizer"));
                }
                (Some(Some(range)), Some(progress)) => {
                    let iterations = range
                        .iterations
                        .as_ref()
                        .is_none_or(|r| r.holds(progress.iterations as f64));
                    let gain = range
                        .gain
                        .as_ref()
                        .is_none_or(|r| progress.gain.is_some_and(|gain| r.holds(gain)));
                    if !iterations || !gain {
                        return Err(mismatch("optimizer"));
                    }
                }
            }
        }
        // A focus or settings mismatch names the focus and the row's value.
        let focus = || match &state.focus {
            Some(focus) => serde_json::to_string(focus).unwrap_or_default(),
            None => "unavailable".into(),
        };
        if let Some(wanted) = &self.focus {
            let holds = state
                .focus
                .as_ref()
                .is_some_and(|focus| wanted.holds(focus));
            if !holds {
                return Err(format!(
                    "focus is {} on {}, expected {}",
                    focus(),
                    state.screen,
                    serde_json::to_string(wanted).unwrap_or_default()
                ));
            }
        }
        if let Some(expected) = &self.settings {
            let Some(saved) = &state.settings else {
                return Err(format!(
                    "settings are unavailable without a readable settings file; focus is {}",
                    focus()
                ));
            };
            for (pointer, wanted) in expected {
                let actual = saved.get(pointer).unwrap_or(&Value::Null);
                if !same(actual, wanted) {
                    return Err(format!(
                        "setting {pointer} is {actual}, expected {wanted}; focus is {}",
                        focus()
                    ));
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub(super) enum Action {
    /// Press then release within one frame, shorter than any frame. With a
    /// condition, tap once a frame until it holds, at most this many times.
    Tap(Keys, Option<(Condition, u32)>),
    /// Hold until a later release.
    Press(Keys),
    Release(Keys),
    Wait(Condition, f64),
    Check(Condition),
    Screenshot(String),
    /// Click the one enabled egui control with this label.
    Click(String),
}

#[derive(Clone, Debug)]
pub(super) struct Step {
    pub(super) name: Option<String>,
    /// Run the step only when this holds as it starts; otherwise skip it.
    pub(super) when: Option<Condition>,
    /// A wait or repeated tap fails as soon as any of these holds.
    pub(super) fail_when: Vec<Condition>,
    pub(super) action: Action,
}

impl Step {
    /// The conditions the step compares, its `when` first.
    pub(super) fn conditions(&self) -> Vec<&Condition> {
        let action = match &self.action {
            Action::Tap(_, Some((condition, _)))
            | Action::Wait(condition, _)
            | Action::Check(condition) => Some(condition),
            _ => None,
        };
        self.when
            .iter()
            .chain(action)
            .chain(&self.fail_when)
            .collect()
    }

    pub(super) fn describe(&self) -> String {
        let action = match &self.action {
            Action::Tap(keys, None) => format!("tap {}", keys.names()),
            Action::Tap(keys, Some((condition, most))) => format!(
                "tap {} until {} (at most {most})",
                keys.names(),
                condition.describe()
            ),
            Action::Press(keys) => format!("press {}", keys.names()),
            Action::Release(keys) => format!("release {}", keys.names()),
            Action::Wait(condition, timeout) => {
                format!("wait {} (timeout {timeout} s)", condition.describe())
            }
            Action::Check(condition) => format!("check {}", condition.describe()),
            Action::Screenshot(name) => format!("screenshot {name}"),
            Action::Click(label) => format!("click {label:?}"),
        };
        let action = match &self.when {
            Some(condition) => format!("{action} when {}", condition.describe()),
            None => action,
        };
        if self.fail_when.is_empty() {
            return action;
        }
        let failures: Vec<_> = self.fail_when.iter().map(Condition::describe).collect();
        format!("{action}, failing when {}", failures.join(" or "))
    }
}

#[derive(Clone, Debug)]
pub(super) struct Script {
    pub(super) steps: Vec<Step>,
}

impl Script {
    pub(super) fn parse(text: &str) -> Result<Self> {
        let document: Value = serde_json::from_str(text).context("Invalid JSON")?;
        let fields = document
            .as_object()
            .context("Expected an object with a steps list")?;
        if let Some(unknown) = fields
            .keys()
            .find(|k| !["timeout", "steps"].contains(&k.as_str()))
        {
            bail!("Unknown field {unknown:?}; expected timeout or steps");
        }
        let default_timeout = match fields.get("timeout") {
            Some(value) => timeout(value)?,
            None => DEFAULT_TIMEOUT,
        };
        let entries = fields
            .get("steps")
            .and_then(Value::as_array)
            .context("Expected a steps list")?;
        ensure!(!entries.is_empty(), "The steps list is empty");
        let mut held = Vec::new();
        let mut shots = std::collections::HashSet::new();
        let steps = entries
            .iter()
            .enumerate()
            .map(|(i, entry)| {
                let step = Self::step(entry, default_timeout)
                    .with_context(|| format!("Step {}", i + 1))?;
                match &step.action {
                    Action::Press(keys) => {
                        for (name, code) in &keys.0 {
                            ensure!(
                                !held.contains(code),
                                "Step {}: {name} is already held",
                                i + 1
                            );
                            held.push(*code);
                        }
                    }
                    Action::Release(keys) => {
                        for (name, code) in &keys.0 {
                            ensure!(held.contains(code), "Step {}: {name} is not held", i + 1);
                            held.retain(|held| held != code);
                        }
                    }
                    Action::Tap(keys, _) => {
                        if let Some((name, _)) = keys.0.iter().find(|(_, code)| held.contains(code))
                        {
                            bail!("Step {}: {name} is held; release it before tapping", i + 1);
                        }
                    }
                    Action::Screenshot(name) => {
                        ensure!(
                            shots.insert(name.clone()),
                            "Step {}: screenshot {name:?} repeats",
                            i + 1
                        );
                    }
                    Action::Wait(..) | Action::Check(_) | Action::Click(_) => (),
                }
                Ok(step)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self { steps })
    }

    pub(super) fn step(entry: &Value, default_timeout: f64) -> Result<Step> {
        const ACTIONS: [&str; 7] = [
            "tap",
            "press",
            "release",
            "wait",
            "check",
            "screenshot",
            "click",
        ];
        let fields = entry.as_object().context("Expected an object")?;
        let actions: Vec<_> = fields
            .keys()
            .filter(|k| ACTIONS.contains(&k.as_str()))
            .collect();
        ensure!(
            actions.len() == 1,
            "Name exactly one of {}",
            ACTIONS.join(", ")
        );
        let kind = actions[0].as_str();
        let allowed: &[&str] = match kind {
            "wait" => &["name", "timeout", "when", "fail_when"],
            "tap" => &["name", "until", "max_taps", "when", "fail_when"],
            // A skipped press or release would leave held keys unknown.
            "press" | "release" => &["name"],
            _ => &["name", "when"],
        };
        if let Some(unknown) = fields
            .keys()
            .find(|k| k.as_str() != kind && !allowed.contains(&k.as_str()))
        {
            bail!("Unknown field {unknown:?} for {kind}");
        }
        let value = &fields[kind];
        let action = match kind {
            "tap" => {
                let until = fields.get("until").map(Condition::parse).transpose()?;
                let most = match fields.get("max_taps") {
                    None => DEFAULT_MAX_TAPS,
                    Some(value) => {
                        ensure!(until.is_some(), "max_taps needs until");
                        value
                            .as_u64()
                            .filter(|n| (1..=1000).contains(n))
                            .context("max_taps is between 1 and 1000")?
                            as u32
                    }
                };
                Action::Tap(Keys::parse(value)?, until.map(|until| (until, most)))
            }
            "press" => Action::Press(Keys::parse(value)?),
            "release" => Action::Release(Keys::parse(value)?),
            "wait" => Action::Wait(
                Condition::parse(value)?,
                fields.get("timeout").map_or(Ok(default_timeout), timeout)?,
            ),
            "check" => Action::Check(Condition::parse(value)?),
            "screenshot" => {
                let name = value.as_str().context("Expected a screenshot name")?;
                ensure!(
                    !name.is_empty()
                        && name.len() <= 64
                        && name
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
                    "Screenshot names use 1-64 letters, digits, - or _"
                );
                Action::Screenshot(name.to_owned())
            }
            "click" => {
                let label = value.as_str().context("Expected a control label")?;
                ensure!(!label.trim().is_empty(), "Expected a control label");
                Action::Click(label.to_owned())
            }
            _ => unreachable!(),
        };
        let name = fields
            .get("name")
            .map(|name| {
                name.as_str()
                    .map(str::to_owned)
                    .context("Expected a text name")
            })
            .transpose()?;
        let when = fields.get("when").map(Condition::parse).transpose()?;
        let fail_when = match fields.get("fail_when") {
            None => Vec::new(),
            Some(Value::Array(conditions)) => {
                ensure!(
                    !conditions.is_empty(),
                    "fail_when needs a condition or a list of them"
                );
                conditions
                    .iter()
                    .map(Condition::parse)
                    .collect::<Result<_>>()?
            }
            Some(condition) => vec![Condition::parse(condition)?],
        };
        ensure!(
            fail_when.is_empty() || !matches!(action, Action::Tap(_, None)),
            "fail_when needs until"
        );
        Ok(Step {
            name,
            when,
            fail_when,
            action,
        })
    }
}

pub(super) fn timeout(value: &Value) -> Result<f64> {
    let seconds = value.as_f64().context("Expected a timeout in seconds")?;
    ensure!(
        seconds.is_finite() && seconds > 0. && seconds <= 3600.,
        "Timeouts are between 0 and 3600 seconds"
    );
    Ok(seconds)
}
