//! Replay transport state and keyboard mapping shared across input, cameras and replay UI.
use bevy::prelude::*;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Play,
    Start,
    End,
    Reverse,
    Forward,
    StepBack,
    StepForward,
    Slower,
    Faster,
    PreviousEvent,
    NextEvent,
    NextDriver,
    Resume,
    Save,
    Return,
    Seek(u64),
}

#[derive(Resource, Default)]
pub struct Controls {
    pub action: Option<Action>,
    pub error: Option<String>,
    pub live: Option<Transport>,
    pub free_camera_toggle: bool,
    pub help_open: bool,
    /// The Android View tray holds the touch transport's place on screen.
    pub covered: bool,
}

#[derive(Clone, Copy)]
pub struct Transport {
    pub paused: bool,
    pub speed: f64,
}

impl Transport {
    pub fn play_direction(&mut self, reverse: bool) {
        let direction = if reverse { -1. } else { 1. };
        let magnitude = if !self.paused && self.speed.signum() == direction {
            self.speed.abs() + 0.25
        } else {
            1.
        };
        self.speed = direction * magnitude;
        self.paused = false;
    }

    pub fn adjust_speed(&mut self, change: f64) {
        self.speed = self.speed.signum() * (self.speed.abs() + change).max(0.25);
    }
}

pub fn keyboard(keys: &ButtonInput<bevy::input::keyboard::Key>) -> Option<Action> {
    if keys.just_pressed(bevy::input::keyboard::Key::Enter) {
        return Some(Action::Resume);
    }
    [
        ("Space", Action::Play),
        ("ArrowLeft", Action::Reverse),
        ("ArrowRight", Action::Forward),
        ("ArrowUp", Action::Faster),
        ("ArrowDown", Action::Slower),
        ("Comma", Action::StepBack),
        ("Period", Action::StepForward),
        ("Home", Action::Start),
        ("End", Action::End),
    ]
    .into_iter()
    .filter(|(key, _)| crate::input::key_just_pressed(keys, key))
    .map(|(_, action)| action)
    .next_back()
}
