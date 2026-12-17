//! Driving controls use permanent profiles in Settings and local inputs in a race.
use super::*;
use crate::menu::{Menu, driver_picker, profile_editor, setup};
use reverserally_core::simulation::Simulation;
use reverserally_engine::{profiles, save_task::SaveTask};

/// A paused session retains its menu, but only driving controls are editable.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct ProfileAccess<'w> {
    menu: Option<ResMut<'w, Menu>>,
    session: Option<NonSendMut<'w, Simulation>>,
}

pub(super) struct LocalDriver<'a> {
    roster: Option<usize>,
    pub name: &'a str,
    pub bindings: &'a [String; 4],
    pub recovery: Option<&'a String>,
    pub profile: Option<(&'a std::path::Path, &'a str)>,
}

fn multiplayer(menu: &Menu) -> bool {
    menu.screen != setup::Screen::Home && menu.offline_drivers.is_some()
}

pub(super) fn network(sim: Option<&Simulation>, menu: Option<&Menu>) -> bool {
    sim.map_or_else(
        || menu.is_some_and(multiplayer),
        |sim| sim.network.is_some(),
    )
}

pub(super) fn drivers<'a>(
    sim: Option<&'a Simulation>,
    menu: Option<&'a Menu>,
) -> Vec<LocalDriver<'a>> {
    let Some(sim) = sim else {
        let Some(menu) = menu else { return Vec::new() };
        let local = |driver: &'a profiles::Driver, roster| LocalDriver {
            roster,
            name: &driver.name,
            bindings: &driver.bindings,
            recovery: driver.recovery_binding.as_ref(),
            profile: Some((&menu.driver_settings, &driver.id)),
        };
        if multiplayer(menu) {
            return menu
                .multiplayer_profile
                .iter()
                .map(|driver| local(driver, None))
                .collect();
        }
        // Home can still have the previous multiplayer grid parked in the menu.
        let offline = menu.offline_drivers.as_ref().unwrap_or(&menu.drivers);
        return driver_picker::human_profiles(offline)
            .into_iter()
            .map(|i| {
                let roster =
                    (menu.offline_drivers.is_none() && menu.roster.contains(&i)).then_some(i);
                local(&offline[i], roster)
            })
            .collect();
    };
    if sim.playback.is_some() || sim.rewinding() || sim.script.is_some() {
        return Vec::new();
    }
    if let Some(network) = &sim.network {
        // Never use a peer's profile ID, input slot or directory for local edits.
        if let Some(menu) = menu
            && let Some(profile) = &menu.multiplayer_profile
            && let Some(bindings) = network.local_bindings()
        {
            return vec![LocalDriver {
                roster: network.slot(),
                name: &profile.name,
                bindings,
                recovery: profile.recovery_binding.as_ref(),
                profile: Some((&menu.driver_settings, &profile.id)),
            }];
        }
        return Vec::new();
    }
    let bridge = &sim.bridge;
    sim.log
        .launch
        .metadata
        .roster
        .iter()
        .enumerate()
        .filter(|(i, _)| !bridge.ai[*i])
        .map(|(i, driver)| LocalDriver {
            roster: Some(i),
            name: &driver.label,
            bindings: &bridge.bindings[bridge.input_slots[i]],
            recovery: bridge.recovery_bindings[i].as_ref(),
            profile: sim
                .log
                .settings
                .profile_directory
                .as_deref()
                .zip(driver.profile_id.as_deref()),
        })
        .collect()
}

fn apply(sim: &mut Simulation, roster: usize, bindings: [String; 4], recovery: Option<String>) {
    if let Some(network) = &mut sim.network {
        network.set_local_bindings(bindings);
    } else {
        let bridge = &mut sim.bridge;
        bridge.bindings[bridge.input_slots[roster]] = bindings;
        bridge.recovery_bindings[roster] = recovery;
    }
}

pub(super) fn cancel(editor: &mut Editor) {
    editor.driving.capturing = false;
    editor.driving.error.clear();
}

impl ProfileAccess<'_> {
    fn drivers(&self) -> Vec<LocalDriver<'_>> {
        drivers(self.session.as_deref(), self.menu.as_deref())
    }

    pub(super) fn create_profile(&mut self, editor: &mut Editor) {
        if self.session.is_some()
            || editor.close_after_save
            || TABS[editor.tab].0 != "Keybinds"
            || editor.keybind_focus != KeybindFocus::Driving
            || !self.drivers().is_empty()
        {
            return;
        }
        let Some(menu) = self
            .menu
            .as_deref_mut()
            .filter(|menu| menu.modals.options_open)
        else {
            return;
        };
        if !editor.pending.is_empty() {
            editor.save();
        }
        editor.tooltip = default();
        editor.open = false;
        menu.modals.options_open = false;
        menu.modals.resume_keybinds = true;
        if multiplayer(menu) {
            profile_editor::open_multiplayer(menu);
        } else {
            // Home can still have the last multiplayer grid parked in the menu.
            if menu.offline_drivers.is_some() {
                setup::switch_mode(menu, setup::Mode::Single);
            }
            profile_editor::open(menu, None);
        }
    }

    pub(super) fn switch_driver(&self, editor: &mut Editor, delta: i32) {
        let count = self.drivers().len();
        if count > 1 {
            let edit = &mut editor.driving;
            edit.driver = crate::menu::page(edit.driver, delta, count, 1);
            edit.error.clear();
        }
    }

    pub(super) fn rows(&self, driver: usize) -> usize {
        if driver >= self.drivers().len() {
            return 0;
        }
        profile_editor::control_count(network(self.session.as_deref(), self.menu.as_deref()))
    }

    pub(super) fn begin(&mut self, editor: &mut Editor, row: usize) {
        let rows = self.rows(editor.driving.driver);
        if rows == 0 {
            self.create_profile(editor);
            return;
        }
        if row >= rows {
            return;
        }
        editor.driving.row = row;
        editor.driving.error.clear();
        editor.driving.capturing = true;
    }

    pub(super) fn capture(
        &mut self,
        editor: &mut Editor,
        keys: &ButtonInput<Key>,
        physical: Option<&ButtonInput<KeyCode>>,
        pads: Option<&reverserally_visual::gamepad::Gamepads>,
    ) {
        if keys.just_pressed(Key::Escape) {
            cancel(editor);
            return;
        }
        let edit = &mut editor.driving;
        let result = if edit.row == 4 && keys.just_pressed(Key::Backspace) {
            self.rebind(edit, None)
        } else {
            let Some(key) = profile_editor::captured_key(physical, pads.and_then(|p| p.capture()))
            else {
                return;
            };
            key.and_then(|key| self.rebind(edit, Some(key)))
        };
        match result {
            Ok(()) => cancel(editor),
            Err(error) => edit.error = format!("{error:#}"),
        }
    }

    fn rebind(&mut self, edit: &mut DrivingEdit, binding: Option<String>) -> Result<()> {
        let locals = self.drivers();
        let target = locals.get(edit.driver).context("Driver unavailable")?;
        let (bindings, recovery) = profile_editor::rebound_controls(
            target.bindings.clone(),
            target.recovery.cloned(),
            network(self.session.as_deref(), self.menu.as_deref()),
            edit.row,
            binding,
        )?;
        if bindings == *target.bindings && recovery.as_ref() == target.recovery {
            return Ok(());
        }
        // Profiles used in separate races can share keys.
        let recovery_enabled = self.session.as_ref().map_or_else(
            || {
                self.menu
                    .as_ref()
                    .and_then(|m| m.preferences.as_ref())
                    .is_some_and(|args| args.preferences.game.recovery)
            },
            |sim| sim.bridge.recovery_enabled,
        );
        // Two selected profiles may start with the same defaults. Let players
        // resolve those conflicts one row at a time.
        let assigned = if edit.row == 4 {
            recovery.as_ref().filter(|_| recovery_enabled)
        } else {
            Some(&bindings[edit.row])
        };
        if let (Some(roster), Some(key)) = (target.roster, assigned)
            && let Some(other) = locals.iter().find(|other| {
                other.roster.is_some_and(|i| i != roster)
                    && (other.bindings.contains(key)
                        || recovery_enabled && other.recovery == Some(key))
            })
        {
            anyhow::bail!(
                "{} already uses {}.",
                other.name,
                profile_editor::binding_label(key)
            );
        }
        if let Some((directory, id)) = target.profile {
            let directory = directory.to_owned();
            let id = id.to_owned();
            edit.saving = Some(SaveTask::start(move || {
                profiles::save_controls(&directory, &id, bindings, recovery)
            })?);
        } else {
            let roster = target.roster.context("Driver unavailable")?;
            let sim = self.session.as_deref_mut().context("Session ended")?;
            apply(sim, roster, bindings, recovery);
        }
        Ok(())
    }
}

pub(super) fn poll(mut editor: ResMut<Editor>, mut access: ProfileAccess) {
    let Some(task) = &mut editor.driving.saving else {
        return;
    };
    let Some(result) = task.poll() else { return };
    editor.driving.saving = None;
    let close = std::mem::take(&mut editor.driving.close_after_save);
    editor.revision += 1;
    let saved = match result {
        Ok(saved) => saved,
        Err(error) => {
            editor.driving.error = format!("Could not save controls. {error:#}");
            return;
        }
    };
    let network = network(access.session.as_deref(), access.menu.as_deref());
    if let Some(sim) = access.session.as_deref_mut()
        && let Some(roster) = drivers(Some(sim), access.menu.as_deref())
            .iter()
            .find(|driver| driver.profile.is_some_and(|(_, id)| id == saved.id))
            .and_then(|d| d.roster)
    {
        apply(
            sim,
            roster,
            saved.bindings.clone(),
            saved.recovery_binding.clone(),
        );
    }
    if let Some(menu) = access.menu.as_deref_mut() {
        let profile = if network {
            menu.multiplayer_profile
                .as_mut()
                .filter(|p| p.id == saved.id)
        } else {
            menu.offline_drivers
                .as_mut()
                .unwrap_or(&mut menu.drivers)
                .iter_mut()
                .find(|p| p.id == saved.id)
        };
        if let Some(profile) = profile {
            profile.bindings = saved.bindings;
            profile.recovery_binding = saved.recovery_binding;
        }
    }
    if close {
        editor.request_close();
    }
}
