//! Each human's base Dynamic skill for the roster's Pace column, its course
//! and car factors for the first selected track and their car, and whether
//! a few laps alone would help the next round. Lap history is read on a
//! worker; the menu only shows what has arrived.
use super::*;
use reverserally_engine::{
    ai_pace::{self, Advice},
    ai_skills::{BaselineMode, Mode},
    lap_database,
};
use std::collections::BTreeMap;

type Read = Vec<(String, u8, Advice)>;

/// A human's level on a course in a car: what the roster's parts depend on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pair {
    profile: String,
    track: PathBuf,
    reverse: bool,
    style: reverserally_engine::settings::ForceObjectStyle,
    car: PathBuf,
    index: u32,
    /// The level assumed before any evidence.
    configured: u8,
}

/// Base skill, course factor and car factor; None where they could not be
/// read, which is not tried again until lap history may have changed.
type Parts = Option<[i32; 3]>;

/// Pairs remembered at most, oldest dropped first.
const PAIRS: usize = 64;

#[derive(Default)]
pub struct Levels {
    known: BTreeMap<String, (u8, Advice)>,
    job: Option<reverserally_core::loading::Task<Read>>,
    /// Lap history could not be read: not tried again until it may have
    /// changed.
    failed: bool,
    /// The offer of laps alone was answered in this run of the game.
    pub answered: bool,
    /// Laps alone interrupted a race start: start it once they end.
    pub race_after: bool,
    parts: Vec<(Pair, Parts)>,
    parts_job: Option<reverserally_core::loading::Task<Vec<(Pair, Parts)>>>,
}

impl Levels {
    /// The profile's base skill, once read.
    pub fn base(&self, profile: &str) -> Option<u8> {
        self.known.get(profile).map(|level| level.0)
    }

    /// The profile's base skill and its course and car factors on the pair,
    /// once read.
    pub fn parts(&self, pair: &Pair) -> Option<[i32; 3]> {
        self.parts
            .iter()
            .find(|(known, _)| known == pair)
            .and_then(|(_, parts)| *parts)
    }

    /// Lap history changed: read every profile again.
    pub fn forget(&mut self) {
        self.known.clear();
        self.job = None;
        self.failed = false;
        self.parts.clear();
        self.parts_job = None;
    }
}

impl Menu {
    /// Lap history chooses the baseline for this roster's first human.
    pub fn adaptive(&self) -> bool {
        let game = setup::settings(self).game;
        self.setup_mode != setup::Mode::Multiplayer
            && game.ai_skill_mode == Mode::Dynamic
            && game.ai_dynamic_baseline_mode == BaselineMode::Auto
    }

    /// What the roster's Pace column reads a human's level for: the first
    /// selected track as the next race drives it, in the driver's car.
    pub fn pair(&self, driver: &Driver) -> Option<Pair> {
        let track = self.catalog.tracks.get(*self.selected_tracks.first()?)?;
        let game = &self.preferences.as_ref()?.preferences.game;
        (driver.controller != "ai" && track.error.is_none()).then(|| Pair {
            profile: driver.id.clone(),
            track: track.path.clone(),
            reverse: game.reverse_track,
            style: game.force_object_style,
            car: driver.car.clone(),
            index: driver.car_index,
            configured: game.ai_dynamic_baseline,
        })
    }

    /// Before a race against AI, offer laps alone once per run of the game
    /// where the player's recent races surprised the estimate. Returns
    /// whether the offer was made instead of starting.
    pub fn offer_calibration(&mut self) -> bool {
        let player = self
            .roster
            .iter()
            .map(|i| &self.drivers[*i])
            .find(|driver| driver.controller != "ai");
        let ai = self.roster.iter().any(|i| self.drivers[*i].skill.is_some());
        let unexpected = player
            .and_then(|driver| self.levels.known.get(&driver.id))
            .is_some_and(|(_, advice)| *advice == Advice::Unexpected);
        if !unexpected
            || self.levels.answered
            || !ai
            || !self.adaptive()
            || self.race_length() == 0
            || self.modals.lan_open
            || self.lobby.is_some()
            || !self.can_start()
        {
            return false;
        }
        self.levels.answered = true;
        self.modals.notices.push_back(modals::Notice {
            title: "Calibrate the AI".into(),
            message: "Your last two races were far from the pace the AI expected of you.\n\n\
                      Drive a few laps on this track first, beside AI at skills around your \
                      estimate, and the AI will start at your pace. Three consistent laps are \
                      enough; the race starts when you leave."
                .into(),
            pending: false,
            calibration: true,
        });
        self.dirty = true;
        true
    }
}

/// Whether `action` answers the open offer of laps alone.
pub fn answers(menu: &Menu, action: Action) -> bool {
    menu.modals
        .notices
        .front()
        .is_some_and(|notice| notice.calibration)
        && matches!(action, Action::CalibrationLaps | Action::Start)
}

/// Read the base skill of every human in the roster that is still unknown.
pub fn poll(mut menu: ResMut<Menu>) {
    if let Some(result) = menu.levels.job.as_ref().and_then(|job| job.poll()) {
        menu.levels.job = None;
        // A failed read leaves the column empty rather than guessing.
        menu.levels.failed = result.is_err();
        match result {
            Ok(levels) => {
                for (profile, base, advice) in levels {
                    menu.levels.known.insert(profile, (base, advice));
                }
            }
            Err(error) => eprintln!("Cannot read driver skill levels: {error:#}"),
        }
        menu.dirty = true;
    }
    poll_parts(&mut menu);
    if menu.levels.job.is_some() || menu.levels.failed || !menu.adaptive() {
        return;
    }
    let wanted: Vec<String> = menu
        .roster
        .iter()
        .map(|i| &menu.drivers[*i])
        .filter(|driver| driver.controller != "ai" && !menu.levels.known.contains_key(&driver.id))
        .map(|driver| driver.id.clone())
        .collect();
    let Some(args) = menu.preferences.as_ref().filter(|_| !wanted.is_empty()) else {
        return;
    };
    let game = args.preferences.game.clone();
    let Ok(data) = reverserally_engine::paths::data_directory(args.data_dir.as_deref()) else {
        return;
    };
    menu.levels.job = reverserally_core::loading::Task::spawn(move || {
        let database = data.join(lap_database::FILE_NAME);
        wanted
            .into_iter()
            .map(|profile| {
                let laps = ai_pace::load(&database, &profile)?;
                // The base skill belongs to no course or car.
                let query = ai_pace::Query {
                    track: "",
                    car: "",
                    configured_baseline: game.ai_dynamic_baseline,
                    challenge: game.ai_challenge,
                };
                let standing = ai_pace::standing(&laps, &query);
                Ok((profile, standing.base, standing.advice))
            })
            .collect()
    })
    .ok();
}

/// Read the course and car factors of every human in the roster on the
/// first selected track, where not known yet. Decoding the track and car
/// and replaying lap history stay on the worker.
fn poll_parts(menu: &mut Menu) {
    if let Some(result) = menu.levels.parts_job.as_ref().and_then(|job| job.poll()) {
        menu.levels.parts_job = None;
        match result {
            Ok(read) => {
                for (pair, parts) in read {
                    menu.levels.parts.retain(|(known, _)| *known != pair);
                    menu.levels.parts.push((pair, parts));
                }
                let excess = menu.levels.parts.len().saturating_sub(PAIRS);
                menu.levels.parts.drain(..excess);
            }
            Err(error) => eprintln!("Cannot read driver skill factors: {error:#}"),
        }
        menu.dirty = true;
    }
    if menu.levels.parts_job.is_some() || !menu.adaptive() {
        return;
    }
    let mut wanted: Vec<Pair> = menu
        .roster
        .iter()
        .filter_map(|i| menu.pair(&menu.drivers[*i]))
        .filter(|pair| !menu.levels.parts.iter().any(|(known, _)| known == pair))
        .collect();
    wanted.dedup();
    let Some(args) = menu.preferences.as_ref().filter(|_| !wanted.is_empty()) else {
        return;
    };
    let game = args.preferences.game.clone();
    let Ok(data) = reverserally_engine::paths::data_directory(args.data_dir.as_deref()) else {
        return;
    };
    menu.levels.parts_job = reverserally_core::loading::Task::spawn(move || {
        Ok(wanted
            .into_iter()
            .map(|pair| {
                let mut game = game.clone();
                game.ai_dynamic_baseline = pair.configured;
                let parts = reverserally_core::track_baseline::parts(
                    &pair.track,
                    pair.reverse,
                    pair.style,
                    &data,
                    &game,
                    (&pair.profile, &pair.car, pair.index as usize),
                )
                .inspect_err(|error| eprintln!("Cannot read driver skill factors: {error:#}"))
                .ok();
                (pair, parts)
            })
            .collect())
    })
    .ok();
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    /// Race setup with one human and one AI in the roster.
    fn app(dir: &std::path::Path, advice: Option<Advice>) -> App {
        let catalog: Catalog = serde_json::from_value(serde_json::json!({
            "cars":[{"path":"test.car", "name":"Car", "index":0, "group":"Cars"}],
            "tracks":[{"path":"test.trk", "name":"Track", "group":"Tracks"}],
            "groups":["Tracks"], "warnings":[]
        }))
        .unwrap();
        let drivers = default_drivers(catalog.cars.first());
        let human = drivers.iter().position(|d| d.controller != "ai").unwrap();
        let ai = drivers.iter().position(|d| d.controller == "ai").unwrap();
        let mut menu = Menu {
            screen: setup::Screen::Race,
            roster: vec![human, ai],
            driver_slot: 1,
            track: Some(0),
            selected_tracks: vec![0],
            focus: MenuFocus::Tracks,
            laps: 3,
            driver_settings: dir.join("profiles"),
            log: dir.join("race.log"),
            catalog,
            ..default()
        };
        if let Some(advice) = advice {
            let id = drivers[human].id.clone();
            menu.levels.known.insert(id, (100, advice));
        }
        menu.drivers = drivers;
        let mut app = App::new();
        app.insert_resource(menu)
            .init_resource::<reverserally_core::preview::State>()
            .init_resource::<ButtonInput<Key>>()
            .add_message::<AppExit>()
            .add_systems(Update, keyboard);
        app.world_mut().spawn(Window {
            focused: true,
            ..default()
        });
        app
    }

    /// Store a session's laps: an AI's at its skill, the player's at None.
    fn record(
        dir: &std::path::Path,
        player: &str,
        (track, car): (&str, &str),
        (session, mode): (&str, &str),
        laps: &[(Option<f64>, u64, u64)],
    ) {
        let writer = lap_database::Writer::open(
            &dir.join(lap_database::FILE_NAME),
            lap_database::Context {
                session_id: Some(session.into()),
                track_sha256: track.into(),
                track_name: "Course".into(),
                mode: mode.into(),
                track_format: None,
                run_source: "interactive".into(),
                resumed: false,
                game_version: None,
                physics: lap_database::Physics::Probe {
                    physics: reverserally_engine::release::stamp(
                        reverserally_engine::session::PHYSICS,
                    ),
                },
                official_record: None,
                lap_start: 0,
                resumed_from: None,
                tick_hz: None,
                traffic: None,
                probe: Some(serde_json::json!({"kind":"dry"})),
            },
        )
        .unwrap();
        for (slot, (skill, ticks, count)) in laps.iter().enumerate() {
            for number in 1..=*count {
                writer
                    .record(lap_database::Lap {
                        weather: Default::default(),
                        participant: reverserally_engine::session::Driver {
                            id: format!("driver{slot}"),
                            label: "driver".into(),
                            profile_id: Some(if skill.is_some() { "ai" } else { player }.into()),
                            controller: if skill.is_some() {
                                reverserally_engine::session::metadata::Controller::Ai
                            } else {
                                reverserally_engine::session::metadata::Controller::Human
                            },
                            definition_sha256: car.into(),
                            ..Default::default()
                        },
                        effective_skill: *skill,
                        peak_skill: None,
                        number: number as usize + 1,
                        start_tick: number * ticks,
                        end_tick: (number + 1) * ticks,
                        start_sample_tick: number * ticks,
                        start: Default::default(),
                        end: Default::default(),
                        grip: Some(reverserally_engine::physics::tyres::LapGrip {
                            tyre: 1.,
                            water: 1.,
                        }),
                        in_lap: false,
                        out_lap: false,
                        service_ticks: 0,
                        pit_stops: 0,
                        partial: false,
                        traffic_samples: 0,
                        traffic_fraction: None,
                        excursion_ticks: None,
                        sectors: Vec::new(),
                        trajectory: None,
                    })
                    .unwrap();
            }
        }
        writer.flush().unwrap();
    }

    /// A probe at every probed skill lapping `unit` ticks at skill 100.
    fn probe(unit: u64) -> Vec<(Option<f64>, u64, u64)> {
        reverserally_engine::ai_probe::SKILLS
            .iter()
            .map(|skill| {
                let slower = reverserally_engine::physics::skill_trim::response(*skill);
                let ticks = unit as i64 + unit as i64 * slower as i64 / 10_000;
                (Some(f64::from(*skill)), ticks as u64, 1)
            })
            .collect()
    }

    #[test]
    fn the_roster_caches_base_skill_and_course_and_car_factors_until_new_laps() {
        let fixture = reverserally_core::test_fixture::Fixture::new();
        let dir = fixture.0.clone();
        let mut app = app(&dir, None);
        app.add_systems(Update, poll.before(keyboard));
        let mut args = Args::parse_from(["reverserally"]);
        args.data_dir = Some(dir.clone());
        let pair = {
            let mut menu = app.world_mut().resource_mut::<Menu>();
            menu.preferences = Some(args);
            menu.catalog.tracks[0].path = dir.join("test.trk");
            menu.catalog.cars[0].path = dir.join("test.car");
            let human = menu.roster[0];
            menu.drivers[human].car = dir.join("test.car");
            menu.pair(&menu.drivers[human]).unwrap()
        };
        let player = pair.profile.clone();
        let settle = |app: &mut App| {
            let deadline = std::time::Instant::now() + Duration::from_secs(30);
            loop {
                app.update();
                let menu = app.world().resource::<Menu>();
                if let (Some(parts), Some(base)) =
                    (menu.levels.parts(&pair), menu.levels.base(&player))
                {
                    return (parts, base, menu.levels.known[&player].1);
                }
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        // No lap history: the configured baseline, with no factors.
        assert_eq!(settle(&mut app), ([100, 0, 0], 100, Advice::None));
        assert!(!dir.join(lap_database::FILE_NAME).exists());
        // A probe of this course in this car, and a race 5% slower than 100.
        let (track, car) = reverserally_core::track_baseline::identities(
            &dir.join("test.trk"),
            false,
            Default::default(),
            &dir.join("test.car"),
            0,
        )
        .unwrap();
        let ids = (track.as_str(), car.as_str());
        record(&dir, &player, ids, ("probe", "calibration"), &probe(2000));
        record(&dir, &player, ids, ("race", "race"), &[(None, 2100, 6)]);
        // The worker must not re-read history until the session marks it stale.
        app.update();
        assert_eq!(settle(&mut app), ([100, 0, 0], 100, Advice::None));
        app.world_mut().resource_mut::<Menu>().levels.forget();
        let ([base, track, car], known, advice) = settle(&mut app);
        assert!((79..=84).contains(&base), "{base}");
        assert_eq!(advice, Advice::None);
        // The parts share the roster's base; the rest of the surprise is the
        // course's and the car's, and the course takes more of it.
        assert_eq!(base, i32::from(known));
        assert!(track < 0 && car <= 0 && track < car, "{track} {car}");
        // Another track is read anew; a changed car too.
        let menu = app.world().resource::<Menu>();
        let mut other = menu.drivers[menu.roster[0]].clone();
        other.car_index = 1;
        assert!(menu.levels.parts(&menu.pair(&other).unwrap()).is_none());
    }
}
