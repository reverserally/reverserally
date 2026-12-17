//! Race requests (`--race`): an add-on's race started straight after menu
//! boot through race setup's stages. Leaving it exits the game and writes
//! the result file instead of opening Home.
use super::session::stop_driving;
use super::*;
use reverserally_core::race_request::Status;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, MutexGuard};

/// The running request. `App::run` takes the world with it, so `menu::run`
/// keeps a clone of this handle to write the result file after the app stops.
#[derive(Resource, Clone, Default)]
pub struct Request(Arc<Mutex<State>>);

/// What the request's last stopped session published, or why it failed.
#[derive(Default)]
pub struct State {
    pub outcome: Option<Value>,
    pub error: Option<String>,
}

impl Request {
    pub fn state(&self) -> MutexGuard<'_, State> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Menu {
    /// Stage the request as race setup's Start would: a one-round series, so
    /// qualifying, its grid, pole points and Restart behave as in the menu.
    pub fn start_request(
        &mut self,
        request: &reverserally_core::race_request::Request,
    ) -> Result<()> {
        let mut args = self
            .preferences
            .clone()
            .context("Menu preferences are unavailable")?;
        args.menu = false;
        args.no_menu = true;
        args.mode = reverserally_core::Mode::Interactive;
        args.race = None;
        args.result = None;
        args.race_request = None;
        args.hotlap = false;
        args.track = Some(request.track.clone());
        request.apply(&mut args.preferences);
        args.reverse_track = request.reverse;
        if request.seed.is_some() {
            args.seed = request.seed;
        }
        self.log = self.log.with_file_name(format!("menu-{}.log", stamp()));
        let entries = self.request_entries(request)?;
        let game = &args.preferences.game;
        let mut config = reverserally_core::seasons::SavedSeason {
            ai_skill_assignments: vec![None],
            default_rules: reverserally_core::seasons::RoundRules {
                slipstream: game.slipstream,
                force_object_style: game.force_object_style,
                gr2_ai_planning: game.gr2_ai_planning,
                use_track_time: game.use_track_time,
                use_track_weather: game.use_track_weather,
                lighting: game.lighting,
                weather: game.weather,
                reverse_track: request.reverse,
                qualifying: game.qualifying,
                laps: request.laps.unwrap_or(0),
                minutes: request.minutes,
                kilometers: request.kilometers,
                rolling_start: game.rolling_start,
            },
            races: vec![reverserally_core::seasons::Race {
                track: request.track.clone(),
                rules: None,
            }],
            qualifying_results: vec![None],
            schema: reverserally_engine::data_migration::SEASON.stamp(),
            name: None,
            season_id: profiles::new_id(),
            driver_ids: entries
                .iter()
                .map(|entry| entry["profile_id"].as_str().unwrap_or_default().to_owned())
                .collect(),
            entries: None,
            race_setup: Some(reverserally_core::seasons::RaceChoices::capture(game)),
            seed: args.seed,
            points: args.preferences.points,
            // The roster order is the grid, and the queue when qualifying.
            starting_order: reverserally_engine::settings::StartingOrder::Points,
            consumables: args.preferences.consumables,
            extended_starting_grid: game.extended_starting_grid,
            missed_checkpoints: Some(game.missed_checkpoints),
            rally: game.rally,
            extended_grid_wave_time: game.extended_grid_wave_time,
            palette: args.palette.as_ref().map(std::path::absolute).transpose()?,
            no_scenery: args.no_scenery,
            driver_form: reverserally_engine::settings::DriverForm::Off,
            blue_flags: game.blue_flags,
            results: vec![None],
            addons: Default::default(),
        };
        launch::prepare_round_launch(&mut args, &mut config, &self.log, entries)?;
        let path = self.log.with_extension("race.json");
        config.write(&path, true)?;
        self.pending_season = Some(Season {
            args: args.clone(),
            tracks: Default::default(),
            race: 1,
            points: vec![0; config.driver_ids.len()],
            round_points: None,
            saved: Some(reverserally_core::seasons::Save { path, config }),
            request: Some(request.request_id.clone()),
        });
        self.pending = Some(args);
        Ok(())
    }

    /// Each driver over the player profile it names: the profile fills what
    /// the entry leaves out, including controls and the statistics epoch. An
    /// ID naming no profile is the add-on's own driver identity.
    fn request_entries(
        &self,
        request: &reverserally_core::race_request::Request,
    ) -> Result<Vec<Value>> {
        let numbered = !request
            .roster
            .iter()
            .any(|entry| entry.get("input_slot").is_some());
        let mut humans = 0;
        request
            .roster
            .iter()
            .map(|entry| {
                let id = entry["profile_id"].as_str().unwrap_or_default();
                let mut merged = match self.drivers.iter().find(|driver| driver.id == id) {
                    Some(driver) => {
                        let mut base = driver_roster([driver]).remove(0);
                        base["car"] = json!(std::path::absolute(&driver.car)?);
                        base
                    }
                    None => json!({}),
                };
                for (key, value) in entry.as_object().into_iter().flatten() {
                    merged[key] = value.clone();
                }
                let ai = merged["controller"] == "ai";
                let fields = merged.as_object_mut().unwrap();
                let other: &[&str] = if ai {
                    &["input_slot", "bindings", "recovery_binding"]
                } else {
                    &["skill", "pace", "consistency", "aggression", "input_slot"]
                };
                for key in other {
                    if entry.get(key).is_none() {
                        fields.remove(*key);
                    }
                }
                if ai {
                    fields.entry("skill").or_insert(json!(100));
                } else if numbered {
                    fields.insert("input_slot".into(), json!(humans));
                    humans += 1;
                }
                ensure!(fields.contains_key("car"), "Driver {id} needs a car");
                if !fields.contains_key("car_style")
                    && let (Some(car), Some(index)) = (
                        fields["car"].as_str(),
                        fields.get("car_index").and_then(Value::as_u64),
                    )
                {
                    let style = self
                        .car_setups
                        .style(std::path::Path::new(car), index as u32);
                    if !style.is_default() {
                        fields.insert("car_style".into(), json!(style));
                    }
                }
                Ok(merged)
            })
            .collect()
    }
}

/// Start the request once the menu has booted. The loading screen stays up
/// until the race replaces it.
pub fn begin(world: &mut World, request: &reverserally_core::race_request::Request) {
    *world.get_resource_or_init::<Request>().state() = State::default();
    if let Err(error) = world.resource_mut::<Menu>().start_request(request) {
        fail(world, format!("Cannot start the race request: {error:#}"));
    }
}

/// Keep what the session being stopped published.
pub fn capture(world: &mut World) {
    if let Some(request) = world.get_resource::<Request>()
        && reverserally_core::render_shared::active(world)
    {
        request.state().outcome = world
            .non_send::<reverserally_core::simulation::Simulation>()
            .published_result()
            .cloned();
    }
}

/// Closing the window exits without the menu transition: keep what the
/// session on screen published.
pub fn capture_on_exit(world: &mut World) {
    if !world.resource::<Messages<AppExit>>().is_empty() {
        capture(world);
    }
}

/// Leaving the request's race: stop it and exit through the usual saves.
pub fn finish(world: &mut World) {
    reverserally_core::loading::clear(world);
    let stopped = if world.contains_resource::<Session>() {
        stop_driving(world)
    } else {
        Ok(())
    };
    world.remove_resource::<Session>();
    world.remove_resource::<Season>();
    world.remove_resource::<NextRace>();
    if let Err(error) = stopped {
        let mut state = world.resource::<Request>().state();
        if state.outcome.is_none() {
            state.error = Some(format!("{error:#}"));
        }
    }
    world.init_resource::<reverserally_core::quit::Prompt>();
    world
        .resource_mut::<reverserally_core::quit::Prompt>()
        .confirm();
}

pub fn fail(world: &mut World, error: String) {
    world
        .resource::<Request>()
        .state()
        .error
        .get_or_insert(error);
    finish(world);
}

/// After the app stops: write the result file and report the status.
pub fn conclude(handle: &Request, args: &Args, boot_error: Option<&str>) -> Result<()> {
    let Some(request) = &args.race_request else {
        return Ok(());
    };
    let state = handle.state();
    let error = state.error.as_deref().or(boot_error);
    let (status, value) = reverserally_core::race_request::outcome(
        &request.request_id,
        state.outcome.as_ref(),
        error,
    );
    if let Some(path) = &args.result {
        reverserally_core::race_request::write_outcome(path, &value)?;
    }
    match status {
        Status::Completed => Ok(()),
        Status::Failed => anyhow::bail!("{}", error.unwrap_or("Race request failed")),
        Status::Abandoned => Err(reverserally_core::ExitStatus(status.exit_code()).into()),
    }
}
