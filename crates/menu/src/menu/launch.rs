//! Catalog preparation and asynchronous menu boot and launch requests.
use super::*;

const ASSET_GUIDANCE: &str = "Copy .car files into assets/cars and tracks into assets/tracks, then choose Refresh assets in the main menu. The rr-default palette is included with desktop distributions. Import a .pal file too if no palette is available.\n\nOr set Settings > Files > Extra assets folder to your collection, Save and restart.\n\nSee README.md for setup instructions.";
const ANDROID_ASSET_GUIDANCE: &str = "Choose Add assets to import cars, tracks and a .pal palette. Sound packs are optional. Select files or a ZIP collection.";

pub fn forwarded_args(args: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    let mut values = args.into_iter();
    let mut result = Vec::new();
    while let Some(arg) = values.next() {
        let text = arg.to_string_lossy();
        let option = text.split('=').next().unwrap();
        if matches!(
            option,
            "--menu" | "--no-menu" | "--hotlap" | "--calibration"
        ) {
            continue;
        }
        if matches!(
            option,
            "--car"
                | "--car-name"
                | "--car-index"
                | "--track"
                | "--cars-dir"
                | "--tracks-dir"
                | "--laps"
                | "--minutes"
                | "--kilometers"
                // Only a hosted race lobby writes the invitation file.
                | "--eos-invite-out"
        ) {
            if !text.contains('=') {
                values.next();
            }
            continue;
        }
        result.push(arg);
    }
    result.push("--no-menu".into());
    result
}

impl Menu {
    pub fn before_driving(
        &mut self,
        launch: impl FnOnce(&mut Menu) -> Result<()> + Send + Sync + 'static,
    ) -> Result<()> {
        if self.profiles_need_reload {
            self.reload_profiles()?;
        }
        if !self.saves.deferred_profiles || self.setup_mode == setup::Mode::Multiplayer {
            return launch(self);
        }
        ensure!(
            self.can_start(),
            "Choose supported tracks and roster cars before starting"
        );
        let directory = self.driver_settings.clone();
        let drivers = self.drivers.clone();
        self.write_now(
            move || Self::publish_drivers(&directory, &drivers),
            move |menu, result| match result {
                Ok(()) => {
                    menu.saves.deferred_profiles = false;
                    if !menu.saves.quitting
                        && let Err(error) = launch(menu)
                    {
                        menu.report_error(format!("Cannot start driving: {error:#}"));
                    }
                }
                Err(error) => menu.save_failed("profiles", error),
            },
        )
    }

    pub fn start(&mut self) -> Result<()> {
        ensure!(
            !self.android_app()
                || self
                    .preferences
                    .as_ref()
                    .is_some_and(|a| a.palette.is_some()),
            "Import a .pal palette through Add assets before starting a race"
        );
        ensure!(
            !self.android_app()
                || (self.setup_mode != setup::Mode::Multiplayer
                    && self.lobby.is_none()
                    && !self.modals.lan_open),
            "Android supports offline sessions only"
        );
        if self.setup_mode == setup::Mode::Season {
            season_editor::prepare_start(self)?;
        }
        if self.profiles_need_reload {
            self.reload_profiles()?;
        }
        ensure!(
            self.can_start(),
            "Choose supported tracks and roster cars before starting"
        );
        if !self.modals.lan_open {
            profiles::validate_human_keys(
                self.roster.iter().map(|i| &self.drivers[*i]),
                self.preferences
                    .as_ref()
                    .is_some_and(|args| args.preferences.game.recovery),
            )?;
        }
        self.log = self.log.with_file_name(format!("menu-{}.log", stamp()));
        let track = self.race_track().context("Select a track first")?;
        if self.setup_mode != setup::Mode::Multiplayer {
            profiles::validate_collection(&self.drivers)?;
        }
        let roster = self.roster_entries();
        let roster_path = self.log.with_extension("roster.json");
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&roster_path)?;
        serde_json::to_writer_pretty(&mut file, &roster)?;
        use clap::Parser;
        let mut arguments = vec![OsString::from("reverserally-game")];
        arguments.extend(self.launch_args.clone());
        arguments.extend([
            "--roster".into(),
            roster_path.into_os_string(),
            "--track".into(),
            track.path.clone().into_os_string(),
        ]);
        if self.race_length() > 0 {
            arguments.extend([
                match self.distance {
                    RaceDistance::Laps => "--laps",
                    RaceDistance::Minutes => "--minutes",
                    RaceDistance::Kilometers => "--kilometers",
                }
                .into(),
                self.race_length().to_string().into(),
            ]);
        }
        let mut pending = Args::try_parse_from(arguments)?;
        pending.hotlap = self.race_length() == 0 && self.hotlap;
        if let Some(preferences) = &self.preferences {
            pending.inherit_preferences(preferences);
        }
        pending.preferences.game.qualifying = self.qualifying();
        pending.ai_skill_assignment = Some(reverserally_engine::ai_skills::Assignment::fresh(
            &skill_roster(&roster)?,
            &pending.preferences.game,
        )?);
        self.pending_season = if !self.modals.lan_open
            && self.race_length() > 0
            && (self.modals.season_races.is_some()
                || self.selected_tracks.len() > 1
                || self.qualifying_enabled())
        {
            let tracks: Vec<_> = self
                .selected_tracks
                .iter()
                .map(|i| std::path::absolute(&self.catalog.tracks[*i].path))
                .collect::<std::io::Result<_>>()?;
            // A season keeps All rounds and each round's own rules; a series
            // races one set of rules on every track.
            let (default_rules, races) = if self.modals.season_races.is_some() {
                (
                    self.modals
                        .season_defaults
                        .context("Season setup has no All rounds rules")?,
                    season_editor::saved_races(self)?,
                )
            } else {
                (
                    reverserally_core::seasons::RoundRules {
                        slipstream: pending.preferences.game.slipstream,
                        force_object_style: pending.preferences.game.force_object_style,
                        gr2_ai_planning: pending.preferences.game.gr2_ai_planning,
                        use_track_time: pending.preferences.game.use_track_time,
                        use_track_weather: pending.preferences.game.use_track_weather,
                        lighting: pending.preferences.game.lighting,
                        weather: pending.preferences.game.weather,
                        reverse_track: pending.reverse_track,
                        qualifying: pending.preferences.game.qualifying,
                        laps: pending.laps.unwrap_or(0),
                        minutes: pending.minutes,
                        kilometers: pending.kilometers,
                        rolling_start: pending.preferences.game.rolling_start,
                    },
                    tracks
                        .iter()
                        .map(|track| reverserally_core::seasons::Race {
                            track: track.clone(),
                            rules: None,
                        })
                        .collect(),
                )
            };
            let mut config = reverserally_core::seasons::SavedSeason {
                ai_skill_assignments: vec![None; tracks.len()],
                default_rules,
                races,
                qualifying_results: vec![None; tracks.len()],
                schema: reverserally_engine::data_migration::SEASON.stamp(),
                name: self
                    .modals
                    .season_races
                    .as_ref()
                    .and_then(|_| season_editor::chosen_name(self)),
                season_id: profiles::new_id(),
                results: vec![None; tracks.len()],
                driver_ids: self
                    .roster
                    .iter()
                    .map(|i| self.drivers[*i].id.clone())
                    .collect(),
                entries: Some(
                    self.roster
                        .iter()
                        .map(|&i| reverserally_core::seasons::Entry::capture(&self.drivers[i]))
                        .collect::<Result<_>>()?,
                ),
                race_setup: Some(reverserally_core::seasons::RaceChoices::capture(
                    &pending.preferences.game,
                )),
                seed: pending.seed,
                points: pending.preferences.points,
                starting_order: pending.preferences.game.starting_order,
                consumables: pending.preferences.consumables,
                extended_starting_grid: pending.preferences.game.extended_starting_grid,
                missed_checkpoints: Some(pending.preferences.game.missed_checkpoints),
                rally: pending.preferences.game.rally,
                extended_grid_wave_time: pending.preferences.game.extended_grid_wave_time,
                palette: pending
                    .palette
                    .as_ref()
                    .map(std::path::absolute)
                    .transpose()?,
                no_scenery: pending.no_scenery,
                driver_form: pending.preferences.game.driver_form,
                blue_flags: pending.preferences.game.blue_flags,
                addons: Default::default(),
            };
            let path = if config.round_count() > 1 {
                reverserally_engine::paths::data_directory(pending.data_dir.as_deref())?
                    .join("seasons")
                    .join(format!("season-{}.json", stamp()))
            } else {
                self.log.with_extension("qualifying.json")
            };
            prepare_season_args(
                &mut pending,
                &mut config,
                &self.log,
                &self.driver_settings,
                &self.car_setups,
            )?;
            config.write(&path, true)?;
            Some(Season {
                args: pending.clone(),
                tracks: config
                    .races
                    .iter()
                    .skip(1)
                    .map(|race| race.track.clone())
                    .collect(),
                race: 1,
                points: vec![0; self.roster.len()],
                round_points: None,
                saved: Some(reverserally_core::seasons::Save { path, config }),
                request: None,
            })
        } else {
            None
        };
        if pending.qualifying.is_some() {
            if let Some(output) = &pending.out {
                pending.out = Some(output.join("qualifying-0001"));
            }
            if let Some(record) = &pending.record {
                let stem = record.file_stem().unwrap_or_default().to_string_lossy();
                pending.record = Some(record.with_file_name(format!("{stem}-qualifying-0001.rrr")));
            }
        }
        self.pending = Some(pending);
        if self.setup_mode == setup::Mode::Season {
            season_editor::started(self);
        } else {
            setup::navigate(self, setup::Screen::Race);
        }
        Ok(())
    }

    /// A dry calibration Hotlap for the roster's first human on the chosen
    /// track, or on `track` and its direction from Track info: laps the
    /// adaptive baseline reads against the probe, beside AI at skills around
    /// the player's estimate. From the race start's offer the race follows.
    pub fn start_calibration(&mut self, track: Option<(PathBuf, bool)>) -> Result<()> {
        ensure!(
            !self.android_app()
                || self
                    .preferences
                    .as_ref()
                    .is_some_and(|a| a.palette.is_some()),
            "Import a .pal palette through Add assets before driving"
        );
        if self.profiles_need_reload {
            self.reload_profiles()?;
        }
        ensure!(
            self.can_start(),
            "Choose supported tracks and roster cars before starting"
        );
        let player = self
            .roster
            .iter()
            .map(|i| &self.drivers[*i])
            .find(|driver| driver.controller != "ai")
            .context("Add a human driver to the roster first")?;
        profiles::validate_human_keys(
            std::iter::once(player),
            self.preferences
                .as_ref()
                .is_some_and(|args| args.preferences.game.recovery),
        )?;
        let mut roster = driver_roster(std::iter::once(player));
        style_roster(&mut roster, &self.car_setups);
        self.log = self.log.with_file_name(format!("menu-{}.log", stamp()));
        let race_after = track.is_none();
        let (path, reverse) = match track {
            Some(track) => track,
            None => (
                self.race_track()
                    .context("Select a track first")?
                    .path
                    .clone(),
                self.preferences
                    .as_ref()
                    .is_some_and(|args| args.preferences.game.reverse_track),
            ),
        };
        profiles::validate_collection(&self.drivers)?;
        let roster_path = self.log.with_extension("roster.json");
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&roster_path)?;
        serde_json::to_writer_pretty(&mut file, &roster)?;
        use clap::Parser;
        let mut arguments = vec![OsString::from("reverserally-game")];
        arguments.extend(self.launch_args.clone());
        arguments.extend([
            "--roster".into(),
            roster_path.into_os_string(),
            "--track".into(),
            path.into_os_string(),
        ]);
        let mut pending = Args::try_parse_from(arguments)?;
        pending.hotlap = true;
        pending.calibration = true;
        if let Some(preferences) = &self.preferences {
            pending.inherit_preferences(preferences);
        }
        pending.reverse_track = reverse;
        pending.preferences.game.reverse_track = reverse;
        // Wet laps are no evidence.
        let game = &mut pending.preferences.game;
        game.use_track_weather = false;
        game.weather.mode = reverserally_engine::weather::Mode::Fixed;
        game.weather
            .set_preset(reverserally_engine::weather::Preset::Clear);
        pending.ai_skill_assignment = Some(reverserally_engine::ai_skills::Assignment::fresh(
            &skill_roster(&roster)?,
            &pending.preferences.game,
        )?);
        self.pending_season = None;
        self.pending = Some(pending);
        self.levels.race_after = race_after;
        if race_after {
            setup::navigate(self, setup::Screen::Race);
        }
        Ok(())
    }

    pub fn start_benchmark(&mut self, cars: u8) -> Result<()> {
        ensure!(!self.saves_pending(), "Wait for the race save to finish");
        let track = self
            .race_track()
            .context("Select a track in the main menu first")?;
        ensure!(track.error.is_none(), "Choose a supported track");
        let driver =
            self.roster.first().map(|i| &self.drivers[*i]).context(
                "Add a driver to the roster first; its car is used for every benchmark AI",
            )?;
        ensure!(
            self.catalog
                .cars
                .iter()
                .any(|c| c.path == driver.car && c.index == driver.car_index && c.error.is_none()),
            "Choose a supported car for the first roster driver"
        );
        use clap::Parser;
        let mut pending = Args::try_parse_from([
            OsString::from("reverserally-game"),
            "--benchmark".into(),
            cars.to_string().into(),
            "--car".into(),
            driver.car.clone().into_os_string(),
            "--car-index".into(),
            driver.car_index.to_string().into(),
            "--track".into(),
            track.path.clone().into_os_string(),
        ])?;
        if let Some(preferences) = &self.preferences {
            pending.inherit_preferences(preferences);
        }
        pending.primary_color = Some(driver.primary_color);
        pending.secondary_color = Some(driver.secondary_color);
        pending.helmet_color = driver.helmet_color;
        self.pending_season = None;
        self.pending = Some(pending);
        self.modals.options_open = false;
        Ok(())
    }

    pub fn load_season(&mut self, path: &std::path::Path) -> Result<()> {
        let mut config = reverserally_core::seasons::SavedSeason::read(path)?;
        let next = config.next_race().context("This season is complete")?;
        let mut args = self
            .preferences
            .clone()
            .context("Menu preferences are unavailable")?;
        args.menu = false;
        args.no_menu = true;
        args.mode = reverserally_core::Mode::Interactive;
        args.watch = None;
        args.resume_at = None;
        args.resume_checkpoint = None;
        args.scenario = None;
        args.ticks = None;
        args.out = None;
        args.record = None;
        args.screenshot = None;
        args.save_checkpoint = None;
        args.car = None;
        args.car_name = None;
        args.car_index = None;
        args.start_index = None;
        args.primary_color = None;
        args.secondary_color = None;
        args.helmet_color = None;
        args.track = Some(config.track(next).to_path_buf());
        self.log = self.log.with_file_name(format!("menu-{}.log", stamp()));
        prepare_season_args(
            &mut args,
            &mut config,
            &self.log,
            &self.driver_settings,
            &self.car_setups,
        )?;
        let mut points = vec![0u32; config.driver_ids.len()];
        for result in config.results[..next].iter().flatten() {
            for (total, driver) in points.iter_mut().zip(&result.drivers) {
                *total = total
                    .checked_add(driver.points)
                    .context("Season point total overflow")?;
            }
        }
        self.pending_season = Some(Season {
            args: args.clone(),
            tracks: config
                .races
                .iter()
                .skip(next + 1)
                .map(|race| race.track.clone())
                .collect(),
            race: next + 1,
            points,
            round_points: None,
            saved: Some(reverserally_core::seasons::Save {
                path: path.to_path_buf(),
                config,
            }),
            request: None,
        });
        self.pending = Some(args);
        Ok(())
    }
}

/// The skill identity of each roster file entry: its controller, profile, AI
/// skill and pace, which round skill assignment reads.
pub use reverserally_core::menu_shared::skill_roster;

/// Car setups live beside the profile directory, not inside any profile.
pub fn car_setups_file(profiles: &std::path::Path) -> PathBuf {
    profiles.with_file_name("car-setups.json")
}

/// Gives every entry the saved look of its car, whoever drives it.
pub fn style_roster(
    entries: &mut [serde_json::Value],
    setups: &reverserally_engine::car_setups::CarSetups,
) {
    for entry in entries {
        let style = entry["car"]
            .as_str()
            .zip(entry["car_index"].as_u64())
            .map(|(car, index)| setups.style(std::path::Path::new(car), index as u32))
            .unwrap_or_default();
        if !style.is_default() {
            entry["car_style"] = serde_json::json!(style);
        }
    }
}

pub fn driver_roster<'a>(drivers: impl IntoIterator<Item = &'a Driver>) -> Vec<serde_json::Value> {
    let mut human_slot = 0;
    drivers.into_iter().map(|d| {
        let mut entry = serde_json::json!({"name":d.name,"short_name":d.short_name,"car":d.car,"car_index":d.car_index,"controller":d.controller,
            "profile_id":d.id,"statistics_epoch":d.statistics.epoch,"primary_color":d.primary_color,"secondary_color":d.secondary_color});
        if let Some(helmet) = d.helmet_color {
            entry["helmet_color"] = serde_json::json!(helmet);
        }
        if let Some(skill) = d.skill {
            entry["skill"] = serde_json::json!(skill);
            entry["consistency"] = serde_json::json!(d.consistency);
            entry["aggression"] = serde_json::json!(d.aggression);
            entry["pace"] = serde_json::json!(d.pace);
        }
        else {
            entry["input_slot"] = serde_json::json!(human_slot);
            entry["bindings"] = serde_json::json!(d.bindings);
            entry["recovery_binding"] = serde_json::json!(d.recovery_binding);
            human_slot += 1;
        }
        entry
    }).collect()
}

pub fn prepare_season_args(
    args: &mut Args,
    config: &mut reverserally_core::seasons::SavedSeason,
    log: &std::path::Path,
    profile_directory: &std::path::Path,
    car_setups: &reverserally_engine::car_setups::CarSetups,
) -> Result<()> {
    // The season's AI and recovery choices before anything reads them.
    if let Some(choices) = config.race_setup {
        choices.apply(&mut args.preferences.game);
    }
    // Resolve profile IDs at launch/load with the season's own cars, colours
    // and AI ratings. Native rounds consume this transient snapshot.
    let drivers = config.resolve_profiles(profile_directory, args.preferences.game.recovery)?;
    let mut entries = driver_roster(&drivers);
    style_roster(&mut entries, car_setups);
    prepare_round_launch(args, config, log, entries)
}

/// Launch files for the next round of `config` raced by roster `entries`.
pub fn prepare_round_launch(
    args: &mut Args,
    config: &mut reverserally_core::seasons::SavedSeason,
    log: &std::path::Path,
    mut entries: Vec<serde_json::Value>,
) -> Result<()> {
    let round = config.next_race().context("Season is complete")?;
    if config.ai_skill_assignments[round].is_none() {
        config.ai_skill_assignments[round] =
            Some(config.assignment(round, &skill_roster(&entries)?, &args.preferences.game)?);
    }
    args.ai_skill_assignment = config.session_assignment(round, config.needs_qualifying(round))?;
    // Validate captured identities/controllers before writing any launch files.
    args.ai_skill_assignment
        .as_ref()
        .unwrap()
        .apply(&mut skill_roster(&entries)?)?;
    for entry in &mut entries {
        let car = entry["car"]
            .as_str()
            .expect("driver_roster writes each car path as a string");
        entry["car"] = serde_json::json!(std::path::absolute(car)?);
    }
    apply_starting_grid(&mut entries, &config.starting_grid(round))?;
    let roster = log.with_extension("season-roster.json");
    let settings = log.with_extension("season-settings.json");
    args.preferences.points = config.points;
    args.preferences.game.starting_order = config.starting_order;
    args.preferences.consumables = config.consumables;
    args.preferences.game.extended_starting_grid = config.extended_starting_grid;
    configure_round_args(args, config, round);
    for (path, value) in [
        (&roster, serde_json::json!(entries)),
        (&settings, serde_json::json!(args.preferences)),
    ] {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        use std::io::Write;
        file.write_all(&serde_json::to_vec_pretty(&value)?)?;
    }
    args.roster = Some(roster);
    args.settings_file = Some(settings);
    args.seed = config.seed;
    args.palette = config.palette.clone();
    args.no_scenery = config.no_scenery;
    Ok(())
}

pub fn configure_round_args(
    args: &mut Args,
    config: &reverserally_core::seasons::SavedSeason,
    round: usize,
) {
    configure_round_stage(args, config, round, config.needs_qualifying(round));
}

fn configure_round_stage(
    args: &mut Args,
    config: &reverserally_core::seasons::SavedSeason,
    round: usize,
    qualifying: bool,
) {
    let rules = config.rules(round);
    if let Some(choices) = config.race_setup {
        choices.apply(&mut args.preferences.game);
    }
    args.preferences.game.force_object_style = rules.force_object_style;
    args.preferences.game.gr2_ai_planning = rules.gr2_ai_planning;
    args.preferences.game.slipstream = rules.slipstream;
    args.preferences.game.extended_grid_wave_time = config.extended_grid_wave_time;
    args.preferences.game.rolling_start = rules.rolling_start;
    let missed = &mut args.preferences.game.missed_checkpoints;
    *missed = config.missed_checkpoints.unwrap_or(if missed.penalties() {
        reverserally_engine::settings::MissedCheckpoints::Warn
    } else {
        *missed
    });
    args.preferences.game.rally = config.rally;
    args.preferences.game.blue_flags = config.blue_flags;
    args.reverse_track = rules.reverse_track;
    args.preferences.game.reverse_track = rules.reverse_track;
    args.preferences.game.lighting = rules.lighting;
    args.preferences.game.weather = rules.weather;
    args.preferences.game.use_track_time = rules.use_track_time;
    args.preferences.game.use_track_weather = rules.use_track_weather;
    args.preferences.game.qualifying = rules.qualifying;
    args.qualifying = qualifying.then(|| rules.qualifying.length());
    args.hotlap = args.qualifying.is_some();
    args.laps = (args.qualifying.is_none() && rules.laps > 0).then_some(rules.laps);
    args.minutes = if args.qualifying.is_none() {
        rules.minutes
    } else {
        None
    };
    args.kilometers = if args.qualifying.is_none() {
        rules.kilometers
    } else {
        None
    };
    // The race scores the pole its qualifying result gave; qualifying has none.
    args.pole_position = if qualifying { None } else { config.pole(round) };
}

pub fn validate_season_tracks(
    args: &Args,
    config: &reverserally_core::seasons::SavedSeason,
) -> Result<()> {
    let next = config.next_race().context("Season is complete")?;
    let stages: Vec<_> = (next..config.round_count())
        .flat_map(|round| [(round, true), (round, false)])
        .filter(|&(round, qualifying)| !qualifying || config.needs_qualifying(round))
        .collect();
    // Stages are independent, so a few run at once; each holds a whole track.
    // The first failure in schedule order is the one reported.
    reverserally_engine::parallel::indexed_at_most(stages.len(), 3, |stage| {
        let (round, qualifying) = stages[stage];
        let mut args = args.clone();
        args.track = Some(config.track(round).to_path_buf());
        args.ai_skill_assignment = config.session_assignment(round, qualifying)?;
        configure_round_stage(&mut args, config, round, qualifying);
        validate_track_launch(&args, false).with_context(|| {
            format!(
                "Round {} of {} ({}), {}",
                round + 1,
                config.round_count(),
                if qualifying { "qualifying" } else { "race" },
                config.track(round).display()
            )
        })
    })
    .into_iter()
    .collect()
}

/// Exercise ordinary physics and CPU visual preparation without a race log,
/// recording, result or simulation tick. Called only from loading workers.
pub fn validate_track_launch(args: &Args, multiplayer: bool) -> Result<()> {
    let directory = reverserally_engine::paths::data_directory(args.data_dir.as_deref())?;
    let mut options = reverserally_core::session_options(args, &directory);
    // The round's own load probes where it needs to; validation stores nothing.
    options["ai_probe"] = serde_json::json!(false);
    // Nor does it drive the start that times Auto waves: no race runs here.
    if args.preferences.game.extended_grid_wave_time
        == reverserally_engine::physics::start_grid::WaveChoice::Auto
    {
        options["extended_grid_wave_time"] =
            serde_json::json!(reverserally_engine::physics::start_grid::WaveTime::default());
    }
    let session = reverserally_engine::session::Session::with_settings(
        &options,
        &directory,
        args.preferences.clone(),
    )?;
    if multiplayer {
        reverserally_engine::physics::takeover::validate_routes(&session.world)?;
    }
    let (launched, payload) = session.launch(&options)?;
    let ids = session.world.ids.clone();
    let initial = reverserally_core::bridge::Frame::from_world(&session.world)?;
    let launch = &launched.metadata.launch_options;
    let track_data = &launched.track;
    if let Some(length) = args.qualifying {
        reverserally_core::race::Session::new_qualifying(
            track_data,
            length,
            launch.staggered_qualifying,
            &initial,
            ids,
        )?;
    } else if let Some(minutes) = args.minutes {
        reverserally_core::race::Session::new_timed(track_data, minutes, &initial, ids)?;
    } else if let Some(kilometers) = args.kilometers {
        reverserally_core::race::Session::new_kilometers(track_data, kilometers, &initial, ids)?;
    } else if let Some(laps) = launch.laps {
        reverserally_core::race::Session::new(track_data, u32::from(laps), &initial, ids)?;
    }
    let mut track = reverserally_core::track::Asset::decode(&launched.track, &payload)?;
    track.validate()?;
    if let Some(scenery) = &mut track.scenery {
        // Foliage reduction only drops and masks faces: skip that slow step.
        scenery.vary(args.graphics_settings());
    }
    track.validate()?;
    // Checking a round never runs terrain preparation; its own load does.
    track.prepare_terrain(
        args.terrain_filter,
        args.terrain_reconstruction,
        &directory,
        None,
    )?;
    Ok(())
}

pub fn apply_starting_grid(entries: &mut [serde_json::Value], order: &[usize]) -> Result<()> {
    ensure!(
        entries.len() == order.len(),
        "Season roster and grid sizes differ"
    );
    for (slot, &driver) in order.iter().enumerate() {
        entries[driver]["grid_slot"] = serde_json::json!(slot);
    }
    Ok(())
}

pub fn read_catalog(args: &Args) -> Result<Catalog> {
    let cars_dirs: Vec<_> = std::iter::once(&args.cars_dir)
        .chain(&args.additional_cars_dirs)
        .map(std::path::absolute)
        .collect::<std::io::Result<_>>()?;
    let tracks_dirs: Vec<_> = std::iter::once(&args.tracks_dir)
        .chain(&args.additional_tracks_dirs)
        .map(std::path::absolute)
        .collect::<std::io::Result<_>>()?;
    let summaries = reverserally_engine::paths::data_directory(args.data_dir.as_deref())?
        .join(reverserally_engine::assets::catalog::CACHE_FILE);
    let catalogue = reverserally_engine::assets::catalog::catalog_directories_cached(
        &cars_dirs.iter().map(|p| p.as_path()).collect::<Vec<_>>(),
        &tracks_dirs.iter().map(|p| p.as_path()).collect::<Vec<_>>(),
        args.car.as_deref(),
        args.track.as_deref(),
        Some(&summaries),
    );
    let catalog: Catalog = serde_json::from_value(catalogue)?;
    for warning in &catalog.warnings {
        eprintln!("Menu: {warning}");
    }
    Ok(catalog)
}

pub fn prepare_menu(args: &Args) -> Result<Menu> {
    let root = reverserally_engine::paths::data_directory(args.data_dir.as_deref())?;
    let settings_file = std::path::absolute(
        args.settings_file
            .as_deref()
            .unwrap_or(&root.join("settings/settings.json")),
    )?;
    if !settings_file.exists() && args.settings_file.is_none() {
        reverserally_engine::settings::load(&settings_file, true)?;
    }
    reverserally_engine::settings::read(&settings_file).context("Cannot load game settings")?;
    let catalog = read_catalog(args)?;
    let mut groups = catalog.groups.clone();
    groups.sort();
    groups.dedup();
    let car = catalog
        .cars
        .iter()
        .position(|c| {
            if let Some(path) = &args.car {
                path.canonicalize().ok() == c.path.canonicalize().ok()
                    && args.car_index.map_or_else(
                        || {
                            c.name
                                .eq_ignore_ascii_case(args.car_name.as_deref().unwrap_or("Formula"))
                        },
                        |i| c.index == i,
                    )
            } else {
                c.group.eq_ignore_ascii_case("ReverseRally") && c.name == "Marshal"
            }
        })
        .or_else(|| (!catalog.cars.is_empty()).then_some(0));
    let track = catalog
        .tracks
        .iter()
        .position(|t| {
            if let Some(path) = &args.track {
                path.canonicalize().ok() == t.path.canonicalize().ok()
            } else {
                t.name == "Aragon" && t.group == "RR"
            }
        })
        .or_else(|| (!catalog.tracks.is_empty()).then_some(0));
    let asset_guidance = if args.android_app {
        ANDROID_ASSET_GUIDANCE
    } else {
        ASSET_GUIDANCE
    };
    let needs_assets = catalog.cars.is_empty()
        || catalog.tracks.is_empty()
        || args.android_app && args.palette.is_none();
    let mut status = if needs_assets {
        asset_guidance.into()
    } else if catalog.warnings.is_empty() {
        String::new()
    } else {
        format!(
            "{} files unavailable (unsupported or invalid). Details in console.",
            catalog.warnings.len()
        )
    };
    fs::create_dir_all(root.join("output"))?;
    let driver_settings = root.join("settings/profiles");
    let loaded = profiles::load(&driver_settings)?;
    let profile_warnings = loaded.warnings.join("\n\n");
    if !loaded.warnings.is_empty() {
        status = format!(
            "{} profile warnings; see console. {status}",
            loaded.warnings.len()
        );
        for warning in loaded.warnings {
            eprintln!("Profile warning: {warning}");
        }
    }
    let mut drivers = loaded.drivers;
    assign_default_car(&mut drivers, car.map(|i| &catalog.cars[i]));
    let car = catalog.cars.iter().position(|c| {
        drivers
            .first()
            .is_some_and(|d| c.path == d.car && c.index == d.car_index)
    });
    let mut menu = Menu {
        tooltips: default(),
        screen: setup::Screen::Home,
        setup_cursor: 0,
        setup_actions: Vec::new(),
        setup_component: default(),
        setup_component_cursors: default(),
        setup_roster_focus: None,
        touch_ratings: None,
        setup_mode: setup::Mode::Single,
        setup_drafts: default(),
        lobby: None,
        discovery: None,
        modals: modals::State {
            car_picker_closed_by_key: false,
            notices: default(),
            notice_closed_by_key: false,
            lan_open: false,
            search_at: None,
            lan_address: String::new(),
            lan_replace_address: true,
            info_page: None,
            info_closed_by_key: false,
            car_driver: 0,
            car_dropdown: false,
            driver_picker: None,
            driver_picker_closed_by_key: false,
            car_tier: false,
            car_file: 0,
            car_overview_page: 0,
            car_overview_focus: false,
            car_stats: false,
            car_file_images: Vec::new(),
            car_file_notice: String::new(),
            car_preview_image: None,
            car_preview_notice: String::new(),
            folder_dropdown: false,
            folder_cursor: 0,
            folder_scroll: 0,
            folder_query: String::new(),
            folder_typing: false,
            random_tracks: default(),
            driver_stats: None,
            profile_editor: None,
            stats_reset_confirm: false,
            stats_notice: String::new(),
            options_open: false,
            resume_keybinds: false,
            replay_files: None,
            replay_page: 0,
            seasons: default(),
            season_calendar: default(),
            season_snapshot: None,
            season_discard: false,
            row_focus: None,
            season_races: None,
            season_defaults: None,
            season_name: String::new(),
            race_setups: None,
            race_setup_name: String::new(),
        },
        catalog,
        catalog_revision: 0,
        roster_car_images: Vec::new(),
        asset_refresh: None,
        quiet_refresh: false,
        #[cfg(feature = "android-spike")]
        asset_import: None,
        groups,
        car,
        track,
        selected_tracks: Vec::new(),
        car_page: car.unwrap_or(0) / CAR_ROWS,
        track_list: default(),
        focus: MenuFocus::Profiles,
        status,
        pending: None,
        quit_requested: false,
        pending_season: None,
        log: root.join("output").join(format!("menu-{}.log", stamp())),
        launch_args: if args.android_app {
            vec!["--no-menu".into()]
        } else {
            forwarded_args(std::env::args_os().skip(1))
        },
        dirty: true,
        laps: if args.hotlap {
            0
        } else {
            args.laps.unwrap_or(args.preferences.game.race_laps)
        },
        hotlap: args.hotlap || args.preferences.game.hotlap,
        minutes: args.minutes.unwrap_or(args.preferences.game.race_minutes),
        kilometers: args
            .kilometers
            .unwrap_or(args.preferences.game.race_kilometers),
        distance: if args.kilometers.is_some() {
            RaceDistance::Kilometers
        } else if args.minutes.is_some() {
            RaceDistance::Minutes
        } else if args.laps.is_some() || args.hotlap {
            RaceDistance::Laps
        } else {
            args.preferences.game.race_distance
        },
        drivers,
        offline_drivers: None,
        multiplayer_drivers: Vec::new(),
        multiplayer_profile: None,
        multiplayer_join: None,
        roster: Vec::new(),
        driver_slot: 0,
        roster_row: 0,
        car_setups: reverserally_engine::car_setups::CarSetups::load(&car_setups_file(
            &driver_settings,
        ))?,
        driver_settings,
        profiles_need_reload: false,
        profile_page: 0,
        preferences: Some(args.clone()),
        option_revision: 0,
        levels: Default::default(),
        saves: Default::default(),
        after_save: None,
        editor_request: args
            .editor
            .clone()
            .map(|file| reverserally_core::editor_handoff::Request { file, car: None }),
        #[cfg(not(target_os = "android"))]
        update: default(),
        #[cfg(not(target_os = "android"))]
        update_notes: false,
    };
    menu.driver_slot = menu.available_profiles().first().copied().unwrap_or(0);
    menu.save_drivers().context("Cannot save driver profiles")?;
    if !profile_warnings.is_empty() {
        menu.report_error(format!(
            "Driver profiles need attention:\n{profile_warnings}"
        ));
    }
    if needs_assets {
        menu.notify("Game assets needed", asset_guidance);
    }
    if !menu.catalog.warnings.is_empty() {
        menu.notify("Asset warnings", menu.catalog.warnings.join("\n\n"));
    }
    Ok(menu)
}

#[derive(Resource)]
pub struct MenuBoot(pub reverserally_core::loading::Task<Menu>);

/// Why the menu could not open. `App::run` takes the world with it, so
/// `run` keeps a clone of this handle to read after the app stops.
#[derive(Resource, Clone, Default)]
pub struct MenuBootError(std::sync::Arc<std::sync::Mutex<Option<String>>>);

impl MenuBootError {
    /// Show the failure, which closes the game, and fail a race request.
    pub fn report(world: &mut World, message: String) {
        reverserally_core::loading::fail(world, &message);
        if let Some(request) = world.get_resource::<request::Request>() {
            request.state().error.get_or_insert(message.clone());
        }
        *world.get_resource_or_init::<MenuBootError>().slot() = Some(message);
    }

    pub fn message(&self) -> Option<String> {
        self.slot().clone()
    }

    fn slot(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Run the main menu. `presentation` supplies the race, editor and
/// `--ui-script` plugins this crate cannot depend on.
pub fn run(args: &Args, presentation: &reverserally_core::hooks::Presentation) -> Result<()> {
    let root = reverserally_engine::paths::data_directory(args.data_dir.as_deref())?;
    let preparation = args.clone();
    reverserally_visual::graphics_plugins::GraphicsPlugins::prepare(
        args.preferences.graphics.windows_backend,
    )?;
    let mut app = App::new();
    app.insert_resource(MenuBoot(reverserally_core::loading::Task::spawn(
        move || prepare_menu(&preparation),
    )?))
    .insert_resource(Menu::default())
    .insert_resource(super::HOOKS)
    .init_resource::<profile_car_preview::State>()
    .init_resource::<lobby::cars::State>()
    .insert_resource(crate::options::Editor::new(args)?)
    .insert_resource(reverserally_core::preview::State::new(
        reverserally_core::preview::Config {
            force_object_style: args.preferences.game.force_object_style,
            root: root.clone(),
            palette: args
                .preview_palette()
                .as_ref()
                .map(std::path::absolute)
                .transpose()?,
            no_scenery: args.no_scenery,
            scenery_cache: args.is_android().then(|| root.join("cache/scenery")),
            no_trees: args.no_trees,
            no_bushes: args.no_bushes,
            shadow_mode: args.shadow_mode,
            terrain_filter: Some(args.terrain_filter),
            terrain_reconstruction: args.terrain_reconstruction,
            outside_world: args.outside_world,
            no_boundary_wall: !args.preferences.graphics.boundary_wall,
        },
    ))
    .insert_resource(ClearColor(PAPER))
    .insert_resource(idle_updates())
    .add_plugins(
        reverserally_visual::graphics_plugins::GraphicsPlugins
            .with_windows_backend(args.preferences.graphics.windows_backend)
            .set(WindowPlugin {
                primary_window: Some(reverserally_core::window_state::initial_window(
                    args,
                    "ReverseRally",
                    PresentMode::AutoVsync,
                )),
                exit_condition: ExitCondition::DontExit,
                close_when_requested: false,
                ..default()
            }),
    )
    .add_plugins(reverserally_core::ground_material::GroundPlugin)
    .add_plugins(reverserally_core::preview::PreviewPlugin)
    .add_systems(Startup, |mut commands: Commands| {
        commands.spawn((Camera2d, Msaa::Off, IsDefaultUiCamera, MenuCamera));
    })
    .add_systems(
        Update,
        (
            poll_menu_saves,
            asset_refresh::poll,
            levels::poll,
            modals::scroll_notice,
            modals::scroll_description,
            #[cfg(not(target_os = "android"))]
            update::scroll_notes,
            keyboard,
            right_click,
            hover_car,
            (
                track_grid::place_caret,
                buttons,
                track_grid::wheel,
                track_grid::drag,
            )
                .chain(),
            profile_editor::sliders,
            profile_car_preview::tick,
            reverserally_core::preview::tick,
            lobby::tick,
            lobby::cars::tick,
            discovery::tick,
            tooltips::tick,
            #[cfg(not(target_os = "android"))]
            update::poll,
            paint,
        )
            .chain()
            .run_if(menu_active)
            .after(crate::options::Input),
    )
    .add_systems(PostUpdate, (poll_boot, transition).chain());
    #[cfg(feature = "android-spike")]
    app.add_systems(
        Update,
        asset_import::poll
            .run_if(menu_active)
            .before(asset_refresh::poll),
    );
    touch::configure(&mut app, args.android_app);
    if reverserally_core::gpu_timing::enabled(args) {
        app.add_plugins(reverserally_core::gpu_timing::Plugin);
    }
    (presentation.render)(&mut app, presentation);
    if let Some(editor) = presentation.editor {
        editor(&mut app);
    }
    app.add_plugins(reverserally_core::render_warmup::WarmupPlugin(
        args.graphics_settings(),
    ));
    let script = (presentation.ui_script)(&mut app, args)?;
    reverserally_core::loading::begin(app.world_mut(), "Finding cars, tracks and drivers...");
    run_menu(app, args, script)
}

/// Run the menu until its window closes and report how it ended. `App::run`
/// moves the app out, so the handles a failed boot and a race request report
/// through are inserted and cloned first.
pub fn run_menu(
    mut app: App,
    args: &Args,
    script: Option<reverserally_core::hooks::UiScriptOutcome>,
) -> Result<()> {
    let boot_error = MenuBootError::default();
    app.insert_resource(boot_error.clone());
    let race_request = request::Request::default();
    if args.race_request.is_some() {
        app.insert_resource(race_request.clone()).add_systems(
            Last,
            request::capture_on_exit.after(reverserally_core::quit::drain_saves),
        );
    }
    let exit = app.run();
    if let Some(script) = script {
        script.check()?;
    }
    let boot_error = boot_error.message();
    request::conclude(&race_request, args, boot_error.as_deref())?;
    if let Some(error) = boot_error {
        anyhow::bail!("{error}");
    }
    ensure!(
        matches!(exit, AppExit::Success),
        "Menu stopped after an error"
    );
    Ok(())
}
pub fn poll_boot(world: &mut World) {
    if !reverserally_core::loading::presented(world) {
        return;
    }
    let Some(result) = world
        .get_resource::<MenuBoot>()
        .and_then(|boot| boot.0.poll())
    else {
        return;
    };
    world.remove_resource::<MenuBoot>();
    match result {
        Ok(mut menu) => {
            if let Some(args) = menu
                .preferences
                .as_ref()
                .filter(|a| a.menu && a.eos_join.as_ref().is_some_and(|i| i.lobby.is_some()))
                .cloned()
                && let Err(error) = lobby::join(&mut menu, args)
            {
                menu.report_error(format!("Cannot join private lobby: {error:#}"));
            }
            let race_request = menu
                .preferences
                .as_ref()
                .and_then(|args| args.race_request.clone());
            #[cfg(not(target_os = "android"))]
            if race_request.is_none() {
                update::start(&mut menu);
            }
            world.insert_resource(menu);
            // A race request never shows the menu; `transition` queues its race.
            if let Some(request) = race_request {
                request::begin(world, &request);
                return;
            }
            // Let the normal menu layout render beneath the loading screen.
            use bevy::ecs::system::RunSystemOnce;
            if let Err(error) = world.run_system_once(paint) {
                MenuBootError::report(world, format!("Cannot open menu: {error:?}"));
                return;
            }
            reverserally_core::loading::scene_ready(world);
        }
        Err(error) => {
            MenuBootError::report(world, format!("Cannot open menu: {error:#}"));
        }
    }
}
