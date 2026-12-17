//! Publish race, roster and car-style edits as one debounced batch.
use super::*;
use reverserally_engine::{
    car_setups::CarSetups,
    save_task::{SAVE_DELAY, SaveTask},
    settings,
};
use std::collections::BTreeMap;

type Completion = Box<dyn FnOnce(&mut Menu) + Send + Sync>;

struct RaceEdits {
    path: PathBuf,
    fields: BTreeMap<&'static str, serde_json::Value>,
    preferences: Option<Args>,
    laps: u32,
    minutes: u32,
    kilometers: u32,
    distance: RaceDistance,
    hotlap: bool,
}

#[derive(Default)]
struct Edits {
    race: Option<RaceEdits>,
    drivers: BTreeMap<String, Driver>,
    styles: Option<CarSetups>,
}

impl Edits {
    fn is_empty(&self) -> bool {
        self.race.is_none() && self.drivers.is_empty() && self.styles.is_none()
    }
}

#[derive(Default)]
struct SaveErrors {
    race: Option<anyhow::Error>,
    drivers: BTreeMap<String, anyhow::Error>,
    styles: Option<anyhow::Error>,
}

#[derive(Default)]
pub struct Saves {
    pending: Edits,
    last_edit: Option<Duration>,
    writing: Option<(SaveTask<SaveErrors>, Edits)>,
    pub explicit: Option<SaveTask<Completion>>,
    pub calibration_track: Option<(PathBuf, bool)>,
    pub deferred_profiles: bool,
    pub quitting: bool,
    failed: bool,
}

impl Menu {
    pub fn queue_race_edit(
        &mut self,
        path: PathBuf,
        fields: Vec<(&'static str, serde_json::Value)>,
    ) {
        let pending = self.saves.pending.race.get_or_insert_with(|| RaceEdits {
            path,
            fields: BTreeMap::new(),
            preferences: self.preferences.clone(),
            laps: self.laps,
            minutes: self.minutes,
            kilometers: self.kilometers,
            distance: self.distance,
            hotlap: self.hotlap,
        });
        pending.fields.extend(fields);
        self.saves.last_edit = None;
    }

    pub fn edit_driver(&mut self, index: usize, draft: Driver) {
        if self.drivers[index] == draft {
            return;
        }
        let before = std::mem::replace(&mut self.drivers[index], draft);
        if self.setup_mode != setup::Mode::Multiplayer {
            self.saves
                .pending
                .drivers
                .entry(before.id.clone())
                .or_insert(before);
            self.saves.last_edit = None;
        }
        self.dirty = true;
    }

    pub fn mark_style_edit(&mut self, before: CarSetups) {
        self.saves.pending.styles.get_or_insert(before);
        self.saves.last_edit = None;
    }

    pub fn write_now<T: Send + Sync + 'static>(
        &mut self,
        write: impl FnOnce() -> Result<T> + Send + 'static,
        complete: impl FnOnce(&mut Menu, Result<T>) + Send + Sync + 'static,
    ) -> Result<()> {
        ensure!(!self.saves_pending(), "Wait for the current save");
        self.saves.explicit = Some(SaveTask::start(move || {
            let result = write();
            Ok(Box::new(move |menu: &mut Menu| complete(menu, result)) as Completion)
        })?);
        Ok(())
    }

    pub fn saves_pending(&self) -> bool {
        !self.saves.pending.is_empty()
            || self.saves.writing.is_some()
            || self.saves.explicit.is_some()
    }

    pub fn save_before(&mut self, action: Action) -> bool {
        if !self.saves_pending() {
            return false;
        }
        self.after_save = Some(action);
        true
    }

    pub fn poll_saves(&mut self, now: Duration, flush: bool) {
        if let Some(result) = self.saves.explicit.as_mut().and_then(SaveTask::poll) {
            self.saves.explicit = None;
            match result {
                Ok(complete) => complete(self),
                Err(error) => self.save_failed("menu edit", error),
            }
            self.dirty = true;
        }
        if let Some(result) = self
            .saves
            .writing
            .as_mut()
            .and_then(|(task, _)| task.poll())
        {
            let (_, edits) = self.saves.writing.take().unwrap();
            self.complete_edits(edits, result);
        }
        if self.saves.pending.is_empty()
            || (!flush && now < *self.saves.last_edit.get_or_insert(now) + SAVE_DELAY)
            || self.saves.writing.is_some()
            || self.saves.explicit.is_some()
        {
            return;
        }
        let edits = std::mem::take(&mut self.saves.pending);
        let race = edits
            .race
            .as_ref()
            .map(|race| (race.path.clone(), race.fields.clone()));
        let drivers = self
            .drivers
            .iter()
            .filter(|driver| {
                edits
                    .drivers
                    .get(&driver.id)
                    .is_some_and(|before| before != *driver)
            })
            .cloned()
            .collect::<Vec<_>>();
        let styles = edits
            .styles
            .as_ref()
            .filter(|before| **before != self.car_setups)
            .map(|_| self.car_setups.clone());
        let directory = self.driver_settings.clone();
        if race.is_some() {
            self.status = "Saving race setup?".into();
        }
        if race.is_none() && drivers.is_empty() && styles.is_none() {
            return;
        }
        match SaveTask::start(move || {
            let race = race.and_then(|(path, fields)| {
                settings::save_fields(&path, &fields.into_iter().collect::<Vec<_>>()).err()
            });
            let drivers = drivers
                .into_iter()
                .filter_map(|driver| {
                    profiles::save(&directory, &driver)
                        .err()
                        .map(|error| (driver.id, error))
                })
                .collect();
            let styles =
                styles.and_then(|styles| styles.save(&launch::car_setups_file(&directory)).err());
            Ok(SaveErrors {
                race,
                drivers,
                styles,
            })
        }) {
            Ok(task) => self.saves.writing = Some((task, edits)),
            Err(error) => self.complete_edits(edits, Err(error)),
        }
    }

    fn complete_edits(&mut self, edits: Edits, result: Result<SaveErrors>) {
        let failed = result.is_err();
        let errors = match result {
            Ok(errors) => errors,
            Err(error) => {
                self.save_failed("menu edits", error);
                SaveErrors::default()
            }
        };
        if let Some(race) = edits.race {
            if failed || errors.race.is_some() {
                self.saves.pending.race = None;
                self.preferences = race.preferences;
                self.laps = race.laps;
                self.minutes = race.minutes;
                self.kilometers = race.kilometers;
                self.distance = race.distance;
                self.hotlap = race.hotlap;
                if let Some(error) = errors.race {
                    self.save_failed("race setup", error);
                }
            } else {
                self.status = "Race setup saved.".into();
            }
            self.dirty = true;
        }
        for (id, before) in edits.drivers {
            if !failed && !errors.drivers.contains_key(&id) {
                continue;
            }
            self.saves.pending.drivers.remove(&id);
            if let Some(driver) = self.drivers.iter_mut().find(|driver| driver.id == id) {
                *driver = before;
            }
        }
        if !errors.drivers.is_empty() {
            let summary = errors
                .drivers
                .into_iter()
                .map(|(id, error)| format!("{id}: {error:#}"))
                .collect::<Vec<_>>()
                .join("\n");
            self.save_failed("profiles", anyhow::anyhow!(summary));
        }
        if let Some(before) = edits.styles
            && (failed || errors.styles.is_some())
        {
            self.car_setups = before;
            self.saves.pending.styles = None;
            if let Some(error) = errors.styles {
                self.save_failed("car setups", error);
            }
        }
    }

    pub fn save_failed(&mut self, what: &str, error: anyhow::Error) {
        self.after_save = None;
        self.saves.calibration_track = None;
        self.saves.failed = true;
        self.report_error(format!(
            "Could not save {what}: {error:#}\n\nThe previous saved values are still in use."
        ));
    }

    pub fn poll_quit_save(&mut self, begin: bool) -> Option<bool> {
        if begin {
            self.after_save = None;
            self.saves.calibration_track = None;
            self.saves.failed = false;
        }
        self.saves.quitting = true;
        self.poll_saves(Duration::ZERO, true);
        self.saves.quitting = false;
        (!self.saves_pending()).then_some(!self.saves.failed)
    }

    pub fn save_in_progress(&self) -> bool {
        self.saves.writing.is_some() || self.saves.explicit.is_some()
    }

    #[doc(hidden)]
    pub fn wait_for_save(&mut self) {
        // Generous: a loaded test machine can stall the writer thread for seconds.
        let deadline = std::time::Instant::now() + Duration::from_secs(60);
        while self.saves_pending() {
            assert!(
                std::time::Instant::now() < deadline,
                "Menu save did not finish"
            );
            self.poll_saves(Duration::ZERO, true);
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use clap::Parser;
    use reverserally_engine::settings::{self, CarStyle};

    fn menu(root: &std::path::Path) -> Menu {
        let settings_file = root.join("settings.json");
        settings::load(&settings_file, true).unwrap();
        let mut args = Args::parse_from(["game"]);
        args.settings_file = Some(settings_file);
        let menu = Menu {
            preferences: Some(args),
            screen: setup::Screen::Race,
            drivers: default_drivers(None),
            laps: 3,
            driver_settings: root.join("profiles"),
            ..default()
        };
        menu.save_drivers().unwrap();
        menu
    }

    fn poll_until_saved(menu: &mut Menu, now: Duration) {
        let deadline = std::time::Instant::now() + Duration::from_secs(60);
        while menu.saves_pending() {
            assert!(std::time::Instant::now() < deadline);
            menu.poll_saves(now, false);
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn held_fixed_skill_pace_and_aggression_publish_only_the_last_values() {
        let fixture = test_fixture::Fixture::new();
        let mut menu = menu(&fixture.0);
        let file = menu.driver_settings.join("default-02.json");
        let before = fs::read(&file).unwrap();
        for i in 0..4 {
            let args = menu.preferences.as_mut().unwrap();
            args.preferences.game.ai_skill_mode = reverserally_engine::ai_skills::Mode::Fixed;
            menu.adjust_driver_skill(1, 1);
            let args = menu.preferences.as_mut().unwrap();
            args.preferences.game.ai_skill_mode = reverserally_engine::ai_skills::Mode::Dynamic;
            menu.adjust_driver_skill(1, 1);
            menu.adjust_driver_aggression(1, 1);
            menu.poll_saves(Duration::from_millis(i * 350), false);
            assert!(menu.saves.writing.is_none());
            assert_eq!(fs::read(&file).unwrap(), before);
        }
        let driver = &menu.drivers[1];
        assert_eq!(
            (driver.skill, driver.pace, driver.aggression),
            (Some(104), 9, 9)
        );
        menu.poll_saves(Duration::from_millis(1549), false);
        assert!(menu.saves.writing.is_none());
        assert_eq!(fs::read(&file).unwrap(), before);
        poll_until_saved(&mut menu, Duration::from_millis(1550));
        assert_eq!(profiles::read_one(&file).unwrap(), menu.drivers[1]);
    }

    fn set_style(menu: &mut Menu, hd: bool) {
        let before = menu.car_setups.clone();
        menu.car_setups.set(
            std::path::Path::new("car.car"),
            0,
            CarStyle {
                hd_model: Some(hd),
                ..default()
            },
        );
        menu.mark_style_edit(before);
    }

    #[test]
    fn car_style_debounces_and_failure_restores_the_last_published_style() {
        let fixture = test_fixture::Fixture::new();
        let mut menu = menu(&fixture.0);
        let file = launch::car_setups_file(&menu.driver_settings);
        set_style(&mut menu, false);
        menu.poll_saves(Duration::ZERO, false);
        set_style(&mut menu, true);
        menu.poll_saves(Duration::from_millis(350), false);
        menu.poll_saves(Duration::from_millis(849), false);
        assert!(!file.exists());
        poll_until_saved(&mut menu, Duration::from_millis(850));
        let saved = CarSetups::load(&file).unwrap();
        assert_eq!(saved, menu.car_setups);
        let original = file.with_extension("original.json");
        fs::rename(&file, &original).unwrap();
        fs::create_dir(&file).unwrap();
        set_style(&mut menu, false);
        menu.adjust_driver_aggression(1, 1);
        menu.wait_for_save();
        assert_eq!(menu.car_setups, saved);
        assert_eq!(CarSetups::load(&original).unwrap(), saved);
        assert_eq!(
            profiles::read_one(&menu.driver_settings.join("default-02.json")).unwrap(),
            menu.drivers[1]
        );
        assert!(menu.status.contains("Could not save car setups"));
    }

    #[test]
    fn failed_profile_write_restores_the_disk_value_even_with_newer_edits() {
        let fixture = test_fixture::Fixture::new();
        let mut menu = menu(&fixture.0);
        let file = menu.driver_settings.join("default-02.json");
        let saved = profiles::read_one(&file).unwrap();
        let lock = fs::OpenOptions::new()
            .write(true)
            .open(menu.driver_settings.join(".store.lock"))
            .unwrap();
        lock.lock().unwrap();
        menu.adjust_driver_aggression(1, 1);
        menu.poll_saves(Duration::ZERO, true);
        menu.adjust_driver_aggression(1, 1);
        assert_eq!(menu.drivers[1].aggression, saved.aggression + 2);
        menu.wait_for_save();
        assert_eq!(menu.drivers[1], saved);
        assert_eq!(profiles::read_one(&file).unwrap(), saved);
        assert!(menu.status.contains("Could not save profiles"));
    }

    #[test]
    fn back_and_confirmed_quit_flush_edits_before_leaving() {
        let fixture = test_fixture::Fixture::new();
        let mut menu = menu(&fixture.0);
        let settings_file = menu
            .preferences
            .as_ref()
            .unwrap()
            .settings_file
            .clone()
            .unwrap();
        let profile_file = menu.driver_settings.join("default-02.json");
        let style_file = launch::car_setups_file(&menu.driver_settings);
        menu.adjust_driver_aggression(1, 1);
        set_style(&mut menu, false);
        let mut app = App::new();
        app.insert_resource(crate::menu::HOOKS);
        reverserally_core::quit::configure(&mut app);
        app.insert_resource(menu).add_systems(
            Update,
            super::super::poll_menu_saves.run_if(reverserally_core::quit::inactive),
        );
        let window = app
            .world_mut()
            .spawn(Window {
                focused: true,
                ..default()
            })
            .id();
        app.world_mut()
            .run_system_once(
                |mut menu: ResMut<Menu>,
                 mut window: Single<&mut Window>,
                 mut exit: MessageWriter<AppExit>| {
                    input::act(Action::Back, &mut menu, &mut window, &mut exit);
                },
            )
            .unwrap();
        assert_eq!(app.world().resource::<Menu>().screen, setup::Screen::Race);
        app.world_mut().resource_mut::<Menu>().wait_for_save();
        app.update();
        assert_eq!(app.world().resource::<Menu>().screen, setup::Screen::Home);
        assert_eq!(profiles::read_one(&profile_file).unwrap().aggression, 6);
        assert_eq!(
            CarSetups::load(&style_file).unwrap(),
            app.world().resource::<Menu>().car_setups
        );

        let mut menu = app.world_mut().resource_mut::<Menu>();
        menu.adjust_driver_aggression(1, 1);
        set_style(&mut menu, true);
        menu.save_race_edit(RaceEdit::Length(RaceDistance::Laps, 9));
        app.world_mut()
            .write_message(bevy::window::WindowCloseRequested { window });
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::Enter);
        let deadline = std::time::Instant::now() + Duration::from_secs(7);
        while app.world().resource::<Messages<AppExit>>().is_empty() {
            assert!(std::time::Instant::now() < deadline);
            app.update();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(profiles::read_one(&profile_file).unwrap().aggression, 7);
        assert_eq!(
            CarSetups::load(&style_file).unwrap(),
            app.world().resource::<Menu>().car_setups
        );
        assert_eq!(settings::read(&settings_file).unwrap().game.race_laps, 9);
    }
}
