//! Race setup, profile selection and persisted menu edits.
use super::*;

impl Menu {
    pub fn for_binding_test(drivers: Vec<Driver>) -> Self {
        Self {
            drivers,
            ..default()
        }
    }

    pub fn binding_profiles(&self) -> impl Iterator<Item = &Driver> {
        self.drivers
            .iter()
            .chain(self.offline_drivers.iter().flatten())
            .chain(self.multiplayer_profile.iter())
    }

    /// Who Track info shows the Dynamic baseline for: the roster's first
    /// human, with the current AI settings.
    pub fn pace(&self) -> Option<reverserally_core::track_baseline::Pace> {
        // Multiplayer never adapts, so its Track info shows no baseline.
        if self.setup_mode == setup::Mode::Multiplayer {
            return None;
        }
        Some(reverserally_core::track_baseline::Pace {
            game: self.preferences.as_ref()?.preferences.game.clone(),
            driver: self
                .roster
                .iter()
                .map(|i| &self.drivers[*i])
                .find(|driver| driver.controller != "ai")
                .map(|driver| {
                    (
                        driver.id.clone(),
                        driver.car.clone(),
                        driver.car_index as usize,
                    )
                }),
        })
    }

    pub fn dynamic_skills(&self) -> bool {
        self.preferences.as_ref().is_none_or(|a| {
            a.preferences.game.ai_skill_mode == reverserally_engine::ai_skills::Mode::Dynamic
        })
    }

    pub fn notify(&mut self, title: impl Into<String>, message: impl Into<String>) {
        self.modals.notices.push_back(modals::Notice {
            title: title.into(),
            message: message.into(),
            pending: false,
            calibration: false,
        });
        self.dirty = true;
    }

    pub fn asset_notice(&mut self, title: &str, message: impl Into<String>) {
        let notice = modals::Notice {
            title: title.into(),
            message: message.into(),
            pending: self.assets_busy(),
            calibration: false,
        };
        if let Some(current) = self.modals.notices.iter_mut().find(|notice| notice.pending) {
            *current = notice;
        } else {
            self.modals.notices.push_front(notice);
        }
        self.dirty = true;
    }

    pub fn report_error(&mut self, message: impl Into<String>) {
        self.status = message.into();
        eprintln!("{}", self.status);
        self.notify("Unable to complete action", self.status.clone());
    }

    pub fn reload_profiles(&mut self) -> Result<()> {
        if self.setup_mode == setup::Mode::Multiplayer {
            return Ok(());
        }
        if self.driver_settings.as_os_str().is_empty() {
            return Ok(());
        }
        self.profiles_need_reload = true;
        let selected: Vec<_> = self
            .roster
            .iter()
            .filter_map(|i| self.drivers.get(*i).map(|driver| driver.id.clone()))
            .collect();
        let focused = self.drivers.get(self.driver_slot).map(|d| d.id.clone());
        // Check the selected files before load can seed a newly missing directory.
        for &i in &self.roster {
            let Some(driver) = self.drivers.get(i) else {
                continue;
            };
            let path = self.driver_settings.join(format!("{}.json", driver.id));
            let loaded = profiles::read_one(&path).with_context(|| format!(
                "Profiles missing or unreadable: {} ({}). Restore this file or remove the driver from the roster, then press Start again.", driver.name, path.display()
            ))?;
            ensure!(
                loaded.id == driver.id,
                "Profile identity changed for {}. Restore its original file or remove the driver from the roster.",
                driver.name
            );
        }
        let loaded = profiles::load(&self.driver_settings)?;
        let missing: Vec<_> = self
            .roster
            .iter()
            .filter_map(|i| self.drivers.get(*i))
            .filter(|driver| !loaded.drivers.iter().any(|loaded| loaded.id == driver.id))
            .map(|driver| driver.name.as_str())
            .collect();
        ensure!(
            missing.is_empty(),
            "Profiles missing or unreadable: {}. Restore these profile files or remove the affected drivers from the roster, then press Start again.",
            missing.join(", ")
        );
        for warning in &loaded.warnings {
            eprintln!("Profile warning: {warning}");
        }
        if !loaded.warnings.is_empty() {
            self.report_error(format!(
                "Driver profiles need attention:\n{}",
                loaded.warnings.join("\n\n")
            ));
        }
        self.drivers = loaded.drivers;
        self.roster = selected
            .iter()
            .filter_map(|id| self.drivers.iter().position(|d| &d.id == id))
            .collect();
        self.roster_row = self.roster_row.min(self.roster.len().saturating_sub(1));
        self.driver_slot = focused
            .and_then(|id| self.drivers.iter().position(|d| d.id == id))
            .unwrap_or(0);
        self.profile_page = self
            .available_profiles()
            .iter()
            .position(|i| *i == self.driver_slot)
            .unwrap_or(0)
            / self.profile_rows();
        self.profiles_need_reload = false;
        self.saves.deferred_profiles = false;
        Ok(())
    }
    pub fn roster_page(&self) -> usize {
        self.roster_row / ROSTER_ROWS
    }

    pub fn page_roster(&mut self, delta: i32) {
        let next = page(self.roster_page(), delta, self.roster.len(), ROSTER_ROWS);
        self.roster_row = (next * ROSTER_ROWS + self.roster_row % ROSTER_ROWS)
            .min(self.roster.len().saturating_sub(1));
        if setup::integrated(self)
            && let Some(&profile) = self.roster.get(self.roster_row)
        {
            self.setup_roster_focus =
                self.setup_actions
                    .get(self.setup_cursor)
                    .and_then(|c| match c.action {
                        Action::RosterDriver(_) => Some(Action::RosterDriver(profile)),
                        Action::OpenCars(_) => Some(Action::OpenCars(profile)),
                        Action::RemoveRaceDriver(_) => Some(Action::RemoveRaceDriver(profile)),
                        _ => None,
                    });
        }
        self.focus = MenuFocus::Roster;
        self.dirty = true;
    }

    /// The car Match gives every racing driver: the focused roster driver's,
    /// or on touch, which has no roster focus, the car of the driver whose
    /// car picker is open.
    pub fn roster_car_to_match(&self) -> Option<&Entry> {
        if self.roster.len() < 2 {
            return None;
        }
        let profile = if self.android_app() {
            Some(self.modals.car_driver)
                .filter(|profile| self.modals.car_dropdown && self.roster.contains(profile))?
        } else {
            if self.focus != MenuFocus::Roster || self.modals.car_dropdown {
                return None;
            }
            *self.roster.get(self.roster_row)?
        };
        let driver = self.drivers.get(profile)?;
        self.catalog.cars.iter().find(|car| {
            car.path == driver.car && car.index == driver.car_index && car.error.is_none()
        })
    }

    pub fn adjust_driver_skill(&mut self, profile: usize, delta: i32) {
        let Some(driver) = self.drivers.get(profile) else {
            return;
        };
        if driver.controller != "ai" {
            return;
        }
        let Some(skill) = driver.skill else { return };
        let dynamic = self.dynamic_skills();
        let current = if dynamic { driver.pace } else { skill };
        let next = (i32::from(current) + delta)
            .clamp(if dynamic { 1 } else { 0 }, if dynamic { 10 } else { 200 })
            as u8;
        if next == current {
            return;
        }
        if self.profiles_need_reload {
            self.report_error("Cannot save profiles while selected profile files are missing or unreadable. Restore the files or remove the affected drivers, then press Start to reload profiles.");
            return;
        }
        let mut draft = driver.clone();
        if dynamic {
            draft.pace = next;
        } else {
            draft.skill = Some(next);
        }
        self.edit_driver(profile, draft);
    }

    /// Steps an AI driver's GR2 aggression rating, 1 to 10, in their profile.
    pub fn adjust_driver_aggression(&mut self, profile: usize, delta: i32) {
        let Some(driver) = self.drivers.get(profile) else {
            return;
        };
        if driver.controller != "ai" {
            return;
        }
        let next = (i32::from(driver.aggression) + delta).clamp(1, 10) as u8;
        if next == driver.aggression {
            return;
        }
        if self.profiles_need_reload {
            self.report_error("Cannot save profiles while selected profile files are missing or unreadable. Restore the files or remove the affected drivers, then press Start to reload profiles.");
            return;
        }
        let mut draft = driver.clone();
        draft.aggression = next;
        self.edit_driver(profile, draft);
    }

    /// Steps an AI driver's GR2 consistency rating, 0 to 10, in their profile.
    pub fn adjust_driver_consistency(&mut self, profile: usize, delta: i32) {
        let Some(driver) = self.drivers.get(profile) else {
            return;
        };
        if driver.controller != "ai" {
            return;
        }
        let next = (i32::from(driver.consistency) + delta).clamp(0, 10) as u8;
        if next == driver.consistency {
            return;
        }
        if self.profiles_need_reload {
            self.report_error("Cannot save profiles while selected profile files are missing or unreadable. Restore the files or remove the affected drivers, then press Start to reload profiles.");
            return;
        }
        let mut draft = driver.clone();
        draft.consistency = next;
        self.edit_driver(profile, draft);
    }

    pub fn match_roster_cars(&mut self, by_pack: bool) {
        if self.profiles_need_reload {
            self.report_error("Cannot save profiles while selected profile files are missing or unreadable. Restore the files or remove the affected drivers, then press Start to reload profiles.");
            return;
        }
        let Some(car) = self.roster_car_to_match().cloned() else {
            return;
        };
        let mut indices = vec![car.index; self.roster.len()];
        if by_pack {
            let pack: Vec<_> = self
                .catalog
                .cars
                .iter()
                .filter(|entry| entry.path == car.path && entry.error.is_none())
                .map(|entry| entry.index)
                .collect();
            for index in &mut indices {
                let choice = match random_index(pack.len()) {
                    Ok(choice) => choice,
                    Err(error) => {
                        self.report_error(format!("Cannot choose random cars: {error}"));
                        return;
                    }
                };
                *index = pack[choice];
            }
        }
        for (profile, index) in self.roster.clone().into_iter().zip(indices) {
            let mut draft = self.drivers[profile].clone();
            draft.car = car.path.clone();
            draft.car_index = index;
            self.edit_driver(profile, draft);
        }
        let name = if by_pack { car.group } else { car.name };
        self.status = format!("All {} drivers now use {name}.", self.roster.len());
    }

    pub fn show_driver_stats(&mut self, profile: usize) {
        if self.drivers.get(profile).is_some() {
            self.modals.stats_reset_confirm = false;
            self.modals.stats_notice.clear();
            self.modals.driver_stats = Some(profile);
            self.dirty = true;
        }
    }

    pub fn available_profiles(&self) -> Vec<usize> {
        (0..self.drivers.len())
            .filter(|&i| {
                !self.android_app()
                    || self.drivers[i].controller != "human"
                    || !self
                        .roster
                        .iter()
                        .any(|&selected| self.drivers[selected].controller == "human")
            })
            .filter(|i| !self.roster.contains(i))
            .collect()
    }

    pub fn save_drivers(&self) -> Result<()> {
        if self.setup_mode == setup::Mode::Multiplayer {
            return Ok(());
        }
        ensure!(
            !self.profiles_need_reload,
            "Cannot save profiles while selected profile files are missing or unreadable. Restore the files or remove the affected drivers, then press Start to reload profiles."
        );
        Self::publish_drivers(&self.driver_settings, &self.drivers)
    }

    pub fn publish_drivers(directory: &std::path::Path, drivers: &[Driver]) -> Result<()> {
        profiles::validate_collection(drivers)?;
        for driver in drivers {
            profiles::save(directory, driver)?;
        }
        Ok(())
    }

    pub fn change_laps(&mut self, delta: i32) {
        if self.rally() {
            self.save_race_edit(RaceEdit::Length(
                RaceDistance::Laps,
                (self.laps as i32 + delta).clamp(1, 999) as u32,
            ));
            return;
        }
        let current = if self.race_length() == 0 && !self.hotlap {
            -1
        } else {
            self.race_length() as i32
        };
        let length = (current + delta).clamp(-1, 999);
        self.save_race_edit(if length <= 0 {
            RaceEdit::Unrestricted(self.distance, length == 0)
        } else {
            RaceEdit::Length(self.distance, length as u32)
        });
    }

    pub fn race_length(&self) -> u32 {
        match self.distance {
            RaceDistance::Laps => self.laps,
            RaceDistance::Minutes => self.minutes,
            RaceDistance::Kilometers => self.kilometers,
        }
    }

    pub fn change_distance(&mut self) {
        if self.rally() {
            return;
        }
        let distance = match self.distance {
            RaceDistance::Laps => RaceDistance::Minutes,
            RaceDistance::Minutes => RaceDistance::Kilometers,
            RaceDistance::Kilometers => RaceDistance::Laps,
        };
        self.save_race_edit(RaceEdit::Distance(distance));
    }

    pub fn rally(&self) -> bool {
        self.preferences
            .as_ref()
            .is_some_and(|a| a.preferences.game.rally.enabled)
    }
    pub fn qualifying(&self) -> QualifyingSettings {
        if self.rally() {
            return QualifyingSettings::default();
        }
        self.preferences
            .as_ref()
            .map(|args| args.preferences.game.qualifying)
            .unwrap_or_default()
    }

    pub fn qualifying_enabled(&self) -> bool {
        self.qualifying().enabled()
    }

    pub fn profile_rows(&self) -> usize {
        PROFILE_ROWS - 1
    }

    pub fn change_qualifying_length(&mut self, delta: i32) {
        let qualifying = self.qualifying();
        let length = (qualifying.length().length as i32 + delta).clamp(0, 999);
        self.save_race_edit(RaceEdit::QualifyingLength(
            qualifying.distance,
            length as u32,
        ));
    }
    pub fn change_qualifying_distance(&mut self) {
        let distance = match self.qualifying().distance {
            QualifyingDistance::Laps => QualifyingDistance::Minutes,
            QualifyingDistance::Minutes => QualifyingDistance::Laps,
        };
        self.save_race_edit(RaceEdit::QualifyingDistance(distance));
    }

    pub fn apply_race_edit(&mut self, edit: RaceEdit) {
        if let RaceEdit::Unrestricted(distance, hotlap) = edit {
            if let Some(args) = &mut self.preferences {
                args.preferences.game.rally.enabled = false;
            }
            self.apply_race_edit(RaceEdit::Length(distance, 0));
            self.hotlap = hotlap;
            return;
        }
        match edit {
            RaceEdit::Rally(enabled) => {
                if let Some(args) = &mut self.preferences {
                    args.preferences.game.rally.enabled = enabled;
                }
                if enabled {
                    self.distance = RaceDistance::Laps;
                    self.laps = self.laps.max(1);
                    self.hotlap = false;
                }
            }
            RaceEdit::Setting(index, delta) => {
                setup::apply_setting(self, index, delta);
            }
            RaceEdit::ReverseTrack(reverse) => {
                use clap::Parser;
                let args = self
                    .preferences
                    .get_or_insert_with(|| Args::parse_from(["game"]));
                args.preferences.game.reverse_track = reverse;
                args.reverse_track = reverse;
            }
            RaceEdit::Length(RaceDistance::Laps, length) => self.laps = length,
            RaceEdit::Length(RaceDistance::Minutes, length) => self.minutes = length,
            RaceEdit::Length(RaceDistance::Kilometers, length) => self.kilometers = length,
            RaceEdit::Distance(distance) => self.distance = distance,
            RaceEdit::QualifyingLength(distance, length) => {
                if let Some(args) = &mut self.preferences {
                    let qualifying = &mut args.preferences.game.qualifying;
                    match distance {
                        QualifyingDistance::Laps => qualifying.laps = length,
                        QualifyingDistance::Minutes => qualifying.minutes = length,
                    }
                }
            }
            RaceEdit::QualifyingDistance(distance) => {
                if let Some(args) = &mut self.preferences {
                    args.preferences.game.qualifying.distance = distance;
                }
            }
            RaceEdit::Unrestricted(..) => unreachable!(),
        }
        if self.setup_mode == setup::Mode::Single && !self.multi_track() {
            self.selected_tracks.truncate(1);
        }
        if self.setup_mode == setup::Mode::Season {
            season_editor::follow_preferences(self);
        }
        self.dirty = true;
    }

    /// Steps one position's or bonus's points, from 0 to 100, and saves it as
    /// a race setup edit.
    pub fn edit_points(&mut self, field: usize, delta: i32) {
        const POSITIONS: [&str; 24] = [
            "/points/positions/0",
            "/points/positions/1",
            "/points/positions/2",
            "/points/positions/3",
            "/points/positions/4",
            "/points/positions/5",
            "/points/positions/6",
            "/points/positions/7",
            "/points/positions/8",
            "/points/positions/9",
            "/points/positions/10",
            "/points/positions/11",
            "/points/positions/12",
            "/points/positions/13",
            "/points/positions/14",
            "/points/positions/15",
            "/points/positions/16",
            "/points/positions/17",
            "/points/positions/18",
            "/points/positions/19",
            "/points/positions/20",
            "/points/positions/21",
            "/points/positions/22",
            "/points/positions/23",
        ];
        let Some(args) = &mut self.preferences else {
            return;
        };
        let points = &mut args.preferences.points;
        let (pointer, value) = match field.checked_sub(POSITIONS.len()) {
            None => match points.positions.get_mut(field) {
                Some(value) => (POSITIONS[field], value),
                None => return,
            },
            Some(0) => ("/points/fastest_lap", &mut points.fastest_lap),
            Some(1) => ("/points/lead_lap", &mut points.lead_lap),
            Some(2) => ("/points/most_laps_led", &mut points.most_laps_led),
            Some(3) => ("/points/pole", &mut points.pole),
            Some(_) => return,
        };
        let next = (i64::from(*value) + i64::from(delta)).clamp(0, 100) as u32;
        if next == *value {
            return;
        }
        *value = next;
        if let Some(file) = args.settings_file.clone() {
            self.queue_race_edit(file, vec![(pointer, serde_json::json!(next))]);
        }
        self.dirty = true;
    }

    pub fn save_race_edit(&mut self, edit: RaceEdit) {
        let Some(path) = self
            .preferences
            .as_ref()
            .and_then(|a| a.settings_file.clone())
        else {
            self.apply_race_edit(edit);
            return;
        };
        let normalized = match edit {
            RaceEdit::Unrestricted(distance, _) => RaceEdit::Length(distance, 0),
            _ => edit,
        };
        let (pointer, value) = match normalized {
            RaceEdit::Rally(enabled) => ("/game/rally/enabled", serde_json::json!(enabled)),
            RaceEdit::Setting(index, delta) => setup::setting_edit(self, index, delta),
            RaceEdit::ReverseTrack(reverse) => ("/game/reverse_track", serde_json::json!(reverse)),
            RaceEdit::Length(distance, length) => (
                match distance {
                    RaceDistance::Laps => "/game/race_laps",
                    RaceDistance::Minutes => "/game/race_minutes",
                    RaceDistance::Kilometers => "/game/race_kilometers",
                },
                serde_json::json!(length),
            ),
            RaceEdit::Distance(distance) => ("/game/race_distance", serde_json::json!(distance)),
            RaceEdit::QualifyingLength(distance, length) => (
                match distance {
                    QualifyingDistance::Laps => "/game/qualifying/laps",
                    QualifyingDistance::Minutes => "/game/qualifying/minutes",
                },
                serde_json::json!(length),
            ),
            RaceEdit::QualifyingDistance(distance) => {
                ("/game/qualifying/distance", serde_json::json!(distance))
            }
            RaceEdit::Unrestricted(..) => unreachable!(),
        };
        let mut edits = Vec::new();
        if matches!(edit, RaceEdit::Rally(true)) {
            edits.extend([
                ("/game/race_distance", serde_json::json!("laps")),
                ("/game/race_laps", serde_json::json!(self.laps.max(1))),
                ("/game/hotlap", serde_json::json!(false)),
            ]);
        }
        if matches!(
            edit,
            RaceEdit::QualifyingLength(..) | RaceEdit::QualifyingDistance(..)
        ) {
            let q = self.qualifying();
            edits.extend([
                ("/game/qualifying/laps", serde_json::json!(q.laps)),
                ("/game/qualifying/minutes", serde_json::json!(q.minutes)),
            ]);
        }
        edits.extend(setup::race_edits(pointer, value));
        if let RaceEdit::Unrestricted(_, hotlap) = edit {
            edits.push(("/game/hotlap", serde_json::json!(hotlap)));
            edits.push(("/game/rally/enabled", serde_json::json!(false)));
        }
        self.queue_race_edit(path, edits);
        self.apply_race_edit(edit);
        self.dirty = true;
    }

    pub fn toggle_driver(&mut self, profile: usize) {
        if self.setup_mode == setup::Mode::Multiplayer && self.roster.first() == Some(&profile) {
            return;
        }
        if self.android_app()
            && self.drivers[profile].controller == "human"
            && !self.roster.contains(&profile)
            && self
                .roster
                .iter()
                .any(|&i| self.drivers[i].controller == "human")
        {
            return;
        }
        if let Some(row) = self.roster.iter().position(|i| *i == profile) {
            self.roster.remove(row);
            if row < self.roster_row {
                self.roster_row -= 1;
            }
            self.roster_row = self.roster_row.min(self.roster.len().saturating_sub(1));
        } else if self.roster.len() < self.driver_limit() {
            self.roster.push(profile);
        } else {
            self.status = format!(
                "The race is full ({} drivers). Remove a driver before adding another.",
                self.driver_limit()
            );
            return;
        }
        if self.roster.is_empty() && self.focus == MenuFocus::Roster {
            self.focus = MenuFocus::Profiles;
            self.driver_slot = profile;
        }
        let profiles = self.available_profiles();
        self.profile_page = self.profile_page.min(
            profiles
                .len()
                .div_ceil(self.profile_rows())
                .saturating_sub(1),
        );
        if !profiles.contains(&self.driver_slot) {
            self.driver_slot = profiles
                .iter()
                .copied()
                .find(|i| *i > self.driver_slot)
                .or_else(|| profiles.last().copied())
                .unwrap_or(0);
        }
        self.status = format!(
            "{} / {} drivers selected. Click a car to change it.",
            self.roster.len(),
            self.driver_limit()
        );
    }

    pub fn roster_entries(&self) -> Vec<serde_json::Value> {
        let mut entries = driver_roster(self.roster.iter().map(|i| &self.drivers[*i]));
        launch::style_roster(&mut entries, &self.car_setups);
        entries
    }

    pub fn driver_limit(&self) -> usize {
        if self.setup_mode == setup::Mode::Multiplayer {
            // Hosting always turns on the extended grid; the lobby metadata
            // has to hold every place.
            return super::lobby::metadata_room(self);
        }
        driver_limit(
            self.preferences.as_ref().is_some_and(|args| {
                args.preferences.game.extended_starting_grid || args.preferences.game.rally.enabled
            }),
            self.selected_tracks
                .iter()
                .filter_map(|&i| self.catalog.tracks.get(i))
                .map(|t| t.grid_slots.max(6))
                .min()
                .unwrap_or(6),
        )
    }

    pub fn can_start(&self) -> bool {
        (!self.android_app()
            || self
                .preferences
                .as_ref()
                .is_some_and(|a| a.palette.is_some()))
            && self.valid_setup()
    }

    pub fn allows_series(&self) -> bool {
        matches!(
            self.setup_mode,
            setup::Mode::Single | setup::Mode::Multiplayer
        ) && self.modals.season_races.is_none()
            && self.race_length() > 0
    }

    /// Whether the track grid holds several tracks: a series or a season's
    /// calendar.
    pub fn multi_track(&self) -> bool {
        self.modals.season_races.is_some() || self.allows_series()
    }

    pub fn valid_setup(&self) -> bool {
        !self.roster.is_empty()
            && (!self.android_app()
                || self
                    .roster
                    .iter()
                    .filter(|&&i| self.drivers[i].controller == "human")
                    .count()
                    <= 1)
            && self.roster.len() <= self.driver_limit()
            && self.roster.iter().all(|i| {
                let d = &self.drivers[*i];
                self.catalog
                    .cars
                    .iter()
                    .any(|car| car.path == d.car && car.index == d.car_index && car.error.is_none())
            })
            && !self.selected_tracks.is_empty()
            && (self.setup_mode != setup::Mode::Season || self.selected_tracks.len() >= 2)
            && self.selected_tracks.len() <= 1024
            && (self.selected_tracks.len() == 1 || self.multi_track())
            && self
                .selected_tracks
                .iter()
                .all(|&i| i < self.catalog.tracks.len() && self.track_problem(i).is_none())
    }

    pub fn race_track(&self) -> Option<&Entry> {
        self.selected_tracks
            .first()
            .and_then(|i| self.catalog.tracks.get(*i))
    }

    pub fn toggle_track(&mut self, track: usize) {
        if !self.multi_track() {
            self.selected_tracks = vec![track];
        } else if self.selected_tracks.contains(&track) {
            self.selected_tracks.retain(|&i| i != track);
            if let Some(races) = &mut self.modals.season_races {
                races.retain(|race| race.track != track);
            }
        } else {
            if self.selected_tracks.len() >= 1024 {
                self.status = "A race series supports up to 1024 races.".into();
                return;
            }
            self.selected_tracks.push(track);
            let rules = self
                .modals
                .season_defaults
                .unwrap_or_else(|| season_editor::defaults(self));
            if let Some(races) = &mut self.modals.season_races {
                races.push(season_editor::Race {
                    track,
                    rules,
                    custom: false,
                });
            }
        }
        self.update_track_status();
    }

    /// Empties a series or a season's calendar.
    pub fn clear_tracks(&mut self) {
        if !self.multi_track() {
            return;
        }
        self.selected_tracks.clear();
        if let Some(races) = &mut self.modals.season_races {
            races.clear();
            self.modals.season_calendar.selected = None;
            season_editor::ensure_draft(self);
        }
        self.update_track_status();
        self.dirty = true;
    }

    pub fn update_track_status(&mut self) {
        if let Some((track, problem)) = self
            .selected_tracks
            .iter()
            .find_map(|&i| Some((self.catalog.tracks.get(i)?, self.track_problem(i)?)))
        {
            self.status = format!("{}: {problem}", track.name);
            return;
        }
        if self.roster.len() > self.driver_limit() {
            self.status = if self.setup_mode == setup::Mode::Multiplayer {
                format!(
                    "The lobby has room for {} drivers with this car pack and these tracks. Remove drivers or choose a pack with fewer cars.",
                    self.driver_limit()
                )
            } else {
                format!(
                    "Selected tracks allow {} drivers. Remove drivers or enable Extended starting grid.",
                    self.driver_limit()
                )
            };
            return;
        }
        self.status = match self.race_track() {
            Some(first) => format!(
                "{} tracks selected. Next race: {}.",
                self.selected_tracks.len(),
                first.name
            ),
            None => "Select at least one track with Space or a click.".into(),
        };
    }

    pub fn select_track(&mut self, track: Option<usize>) {
        self.track = track;
        self.status = match track {
            Some(i) => match self.track_problem(i) {
                Some(reason) => format!("{}: {reason}", self.catalog.tracks[i].name),
                None => self
                    .car
                    .and_then(|i| self.catalog.cars.get(i))
                    .and_then(|c| c.error.clone())
                    .unwrap_or_default(),
            },
            None => "No tracks listed.".into(),
        };
    }

    /// Tracks that match every word of the search in their name or folder,
    /// from every folder, or without a search the tracks of the shown
    /// folders: folder by folder, in catalog order within one.
    pub fn tracks(&self) -> Vec<usize> {
        let list = &self.track_list;
        let terms: Vec<_> = list
            .query
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        let mut tracks: Vec<usize> = self
            .catalog
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                let (name, group) = (t.name.to_lowercase(), t.group.to_lowercase());
                (!terms.is_empty() || list.folders.is_empty() || list.folders.contains(&t.group))
                    && terms.iter().all(|w| name.contains(w) || group.contains(w))
            })
            .map(|(i, _)| i)
            .collect();
        tracks.sort_by_cached_key(|&i| {
            let group = &self.catalog.tracks[i].group;
            self.groups
                .iter()
                .position(|g| g == group)
                .unwrap_or(usize::MAX)
        });
        tracks
    }

    /// Why a track cannot start in this mode with this roster: a decoding
    /// error or no AI route while AI may drive. A human-only roster races
    /// without one; multiplayer always needs one for AI takeovers.
    pub fn track_problem(&self, track: usize) -> Option<String> {
        let entry = self.catalog.tracks.get(track)?;
        if let Some(error) = &entry.error {
            return Some(error.clone());
        }
        let multiplayer = self.setup_mode == setup::Mode::Multiplayer;
        if !entry.ai_route {
            if multiplayer {
                return Some("No AI route: multiplayer needs one for AI takeovers.".into());
            }
            if self
                .roster
                .iter()
                .any(|&i| self.drivers.get(i).is_some_and(|d| d.controller != "human"))
            {
                return Some("No AI route: only human drivers can race here.".into());
            }
        }
        None
    }
}
