use super::*;
use clap::Parser;
use reverserally_core::test_fixture::Fixture;

/// Season mode with Track B then Track A as rounds following All rounds.
pub fn menu(fixture: &Fixture) -> Menu {
    let entry = |path: PathBuf, name: &str| Entry {
        lap_length: 0,
        path,
        name: name.into(),
        group: "Test tracks".into(),
        index: 0,
        error: None,
        stats: None,
        grid_slots: 6,
        hd: false,
        hd_wheels: false,
        hd_head: false,
        hd_texture: false,
        gr2: false,
        ai_route: true,
        pit_crews: true,
    };
    let car = entry(fixture.0.join("test.car"), "Formula");
    fs::copy(fixture.0.join("test.trk"), fixture.0.join("second.trk")).unwrap();
    let mut args = Args::try_parse_from(["game", "--no-menu"]).unwrap();
    args.data_dir = Some(fixture.0.clone());
    args.palette = Some(fixture.0.join("test.pal"));
    let mut menu = Menu {
        drivers: default_drivers(Some(&car)),
        groups: vec!["Test tracks".into()],
        roster: vec![1, 0],
        catalog: Catalog {
            cars: vec![car],
            tracks: vec![
                entry(fixture.0.join("test.trk"), "Track A"),
                entry(fixture.0.join("second.trk"), "Track B"),
            ],
            ..default()
        },
        selected_tracks: vec![1, 0],
        laps: 3,
        preferences: Some(args),
        setup_mode: setup::Mode::Season,
        screen: setup::Screen::Race,
        ..default()
    };
    ensure_draft(&mut menu);
    menu
}

fn rounds(menu: &Menu) -> Vec<(usize, RoundRules, bool)> {
    races(menu)
        .iter()
        .map(|race| (race.track, race.rules, race.custom))
        .collect()
}

#[test]
fn rounds_follow_all_rounds_until_they_have_their_own_rules() {
    let fixture = Fixture::new();
    let mut menu = menu(&fixture);
    assert_eq!(menu.modals.season_name, "My season");
    assert!(
        rounds(&menu).iter().all(|(_, rules, custom)| {
            !custom && *rules == menu.modals.season_defaults.unwrap()
        })
    );
    // A round edit gives that round its own rules; All rounds still reach the rest.
    act(&mut menu, Edit::RaceLength(Some(0), 2));
    act(&mut menu, Edit::RaceLength(None, 4));
    let defaults = menu.modals.season_defaults.unwrap();
    assert_eq!(defaults.laps, 7);
    let [(_, first, first_custom), (_, second, second_custom)] = rounds(&menu)[..] else {
        unreachable!()
    };
    assert!(first_custom && !second_custom);
    assert_eq!((first.laps, second), (5, defaults));
    // Back at All rounds' rules, a round follows them again.
    act(&mut menu, Edit::RaceLength(Some(0), 2));
    assert!(!races(&menu)[0].custom);
    assert_eq!(races(&menu)[0].rules, defaults);
    act(&mut menu, Edit::Reverse(Some(1)));
    assert!(races(&menu)[1].custom);
    act(&mut menu, Edit::Reset(1));
    assert!(!races(&menu)[1].custom);
    assert_eq!(races(&menu)[1].rules, defaults);
    // Every rule control reaches the selected round only.
    for edit in [
        Edit::RaceUnit(Some(1)),
        Edit::RaceLength(Some(1), 4),
        Edit::QualiLength(Some(1), 2),
        Edit::QualiPenalty(Some(1)),
        Edit::QualiStart(Some(1)),
        Edit::Condition(Some(1), "/game/lighting/start_time", 1),
        Edit::Condition(Some(1), "/game/lighting/cycle_minutes", 15),
        Edit::Condition(Some(1), "/game/weather/mode", 1),
    ] {
        act(&mut menu, edit);
    }
    let rules = races(&menu)[1].rules;
    assert_eq!((rules.laps, rules.minutes), (0, Some(11)));
    assert_eq!(
        rules.qualifying.length().length,
        defaults.qualifying.length().length + 2
    );
    assert_eq!(rules.qualifying.contact_penalty, SceneryPenalty::HumanOnly);
    assert!(!rules.use_track_time);
    assert_eq!(rules.lighting.cycle_minutes, 15);
    assert_eq!(
        rules.weather.mode,
        reverserally_engine::weather::Mode::Scenario
    );
    assert_eq!(races(&menu)[0].rules, defaults);
    rules.validate().unwrap();
}

#[test]
fn calendar_moves_duplicates_and_removals_keep_tracks_and_selection() {
    let fixture = Fixture::new();
    let mut menu = menu(&fixture);
    act(&mut menu, Edit::Duplicate(1));
    assert_eq!(menu.modals.season_calendar.selected, Some(2));
    act(&mut menu, Edit::Reverse(Some(2)));
    let custom = races(&menu)[2].rules;
    assert_eq!(menu.selected_tracks, [1, 0, 0]);
    act(&mut menu, Edit::Move(2, -1));
    act(&mut menu, Edit::Move(1, -1));
    assert_eq!(menu.modals.season_calendar.selected, Some(0));
    assert_eq!(menu.selected_tracks, [0, 1, 0]);
    assert_eq!(races(&menu)[0].rules, custom);
    // Removing the selected round selects the one that takes its place.
    act(&mut menu, Edit::Remove(0));
    assert_eq!(menu.modals.season_calendar.selected, Some(0));
    assert_eq!(menu.selected_tracks, [1, 0]);
    act(&mut menu, Edit::Select(Some(1)));
    act(&mut menu, Edit::Remove(1));
    assert_eq!(menu.modals.season_calendar.selected, Some(0));
    act(&mut menu, Edit::Remove(0));
    assert_eq!(menu.modals.season_calendar.selected, None);
    assert!(menu.selected_tracks.is_empty());
    // Selections past the end fall back to All rounds.
    act(&mut menu, Edit::Select(Some(4)));
    assert_eq!(menu.modals.season_calendar.selected, None);
    // Twenty rounds scroll by whole rows; the selection stays in view.
    menu.toggle_track(1);
    for i in 0..19 {
        act(&mut menu, Edit::Duplicate(i));
    }
    assert_eq!(races(&menu).len(), 20);
    assert_eq!(menu.modals.season_calendar.selected, Some(19));
    assert_eq!(menu.modals.season_calendar.scroll, 20 - ROWS);
    scroll_by(&mut menu, -10);
    assert_eq!(menu.modals.season_calendar.scroll, 0);
    scroll_by(&mut menu, 50);
    assert_eq!(menu.modals.season_calendar.scroll, 20 - ROWS);
    scroll_to(&mut menu, 0.);
    assert_eq!(menu.modals.season_calendar.scroll, 0);
    // Up and Down walk the rows, All rounds first, and reveal the one chosen.
    act(&mut menu, Edit::Select(None));
    step(&mut menu, 1);
    assert_eq!(menu.modals.season_calendar.selected, Some(0));
    step(&mut menu, -1);
    assert_eq!(menu.modals.season_calendar.selected, None);
    step(&mut menu, -1);
    assert_eq!(menu.modals.season_calendar.selected, None);
    act(&mut menu, Edit::Select(Some(14)));
    step(&mut menu, 1);
    assert_eq!(menu.modals.season_calendar.selected, Some(15));
    assert_eq!(menu.modals.season_calendar.scroll, 1);
    assert!(matches!(
        menu.modals.row_focus,
        Some(RowFocus::Calendar(Some(15)))
    ));
}

#[test]
fn leaving_season_setup_asks_before_discarding_changes() {
    let fixture = Fixture::new();
    let mut menu = menu(&fixture);
    menu.screen = setup::Screen::Seasons;
    // A new season opens on Tracks & drivers: its calendar is empty.
    hub::act(&mut menu, hub::Edit::New);
    assert_eq!(menu.screen, setup::Screen::Race);
    assert_eq!(menu.setup_component, setup::ComponentFocus::Track);
    assert!(races(&menu).is_empty());
    assert_eq!(menu.roster, [1, 0], "a new season keeps the roster");
    // Leaving an untouched setup asks nothing.
    setup::back(&mut menu);
    assert_eq!(menu.screen, setup::Screen::Seasons);
    assert!(!menu.modals.season_discard);
    hub::act(&mut menu, hub::Edit::New);
    menu.toggle_track(1);
    menu.toggle_track(0);
    setup::back(&mut menu);
    assert!(menu.modals.season_discard);
    assert_eq!(menu.screen, setup::Screen::Race);
    act(&mut menu, Edit::KeepEditing);
    assert!(!menu.modals.season_discard);
    assert_eq!(rounds(&menu).len(), 2);
    setup::back(&mut menu);
    act(&mut menu, Edit::Discard);
    assert_eq!(menu.screen, setup::Screen::Seasons);
    assert!(races(&menu).is_empty());
    assert!(menu.selected_tracks.is_empty());
    assert!(!menu.modals.season_discard);
}

#[test]
fn duplicating_a_saved_season_opens_its_calendar_drivers_and_rules() {
    let fixture = Fixture::new();
    let mut menu = menu(&fixture);
    act(&mut menu, Edit::RaceLength(None, 2));
    act(&mut menu, Edit::RaceStart(Some(1)));
    menu.modals.season_name = "Spring Cup".into();
    menu.preferences
        .as_mut()
        .unwrap()
        .preferences
        .points
        .positions[0] = 50;
    prepare_start(&mut menu).unwrap();
    let saved_rounds = rounds(&menu);
    // A saved season holds what started: rounds, drivers and rules.
    let mut season = reverserally_core::seasons::stored_fixture();
    season.name = Some("Spring Cup".into());
    season.default_rules = menu.modals.season_defaults.unwrap();
    season.races = saved_races(&menu).unwrap();
    season.driver_ids = menu
        .roster
        .iter()
        .map(|&i| menu.drivers[i].id.clone())
        .collect();
    season.points = menu.preferences.as_ref().unwrap().preferences.points;
    season.palette = None;
    season.results = vec![None; 2];
    season.qualifying_results = vec![None; 2];
    season.ai_skill_assignments = vec![None; 2];
    // The season started with the AI in red.
    let mut entries: Vec<_> = menu
        .roster
        .iter()
        .map(|&i| reverserally_core::seasons::Entry::capture(&menu.drivers[i]).unwrap())
        .collect();
    entries[0].primary_color = [200, 0, 0];
    season.entries = Some(entries);
    // ... and with more in-race randomness than race setup has now.
    let mut choices = reverserally_core::seasons::RaceChoices::capture(
        &menu.preferences.as_ref().unwrap().preferences.game,
    );
    choices.ai_skill_randomisation = 2;
    season.race_setup = Some(choices);
    let directory = fixture.0.join("seasons");
    fs::create_dir_all(&directory).unwrap();
    fs::write(
        directory.join("season-1795243895745451439.json"),
        serde_json::to_vec(&season).unwrap(),
    )
    .unwrap();
    // Start from a different setup.
    new_draft(&mut menu);
    menu.roster = vec![0];
    menu.preferences
        .as_mut()
        .unwrap()
        .preferences
        .points
        .positions[0] = 10;
    setup::navigate(&mut menu, setup::Screen::Seasons);
    let entry = &menu.modals.seasons.entries[0];
    assert!(entry.season.is_ok(), "{:?}", entry.season.as_ref().err());
    hub::act(&mut menu, hub::Edit::Duplicate);
    assert_eq!(menu.screen, setup::Screen::Race);
    assert_eq!(menu.setup_component, setup::ComponentFocus::Calendar);
    assert_eq!(menu.modals.season_name, "Spring Cup (copy)");
    assert_eq!(menu.roster, [1, 0]);
    // The season's cars and colours return to the profiles, and its AI
    // choices to race setup, as a template's do.
    assert_eq!(menu.drivers[1].primary_color, [200, 0, 0]);
    assert_eq!(
        menu.preferences
            .as_ref()
            .unwrap()
            .preferences
            .game
            .ai_skill_randomisation,
        2
    );
    assert_eq!(
        menu.preferences
            .as_ref()
            .unwrap()
            .preferences
            .points
            .positions[0],
        50
    );
    let duplicated = rounds(&menu);
    assert_eq!(
        duplicated
            .iter()
            .map(|(track, rules, _)| (*track, *rules))
            .collect::<Vec<_>>(),
        saved_rounds
            .iter()
            .map(|(track, rules, _)| (*track, *rules))
            .collect::<Vec<_>>()
    );
    // Most rounds follow All rounds; the one that differs keeps its own rules.
    assert_eq!(
        duplicated
            .iter()
            .map(|(.., custom)| *custom)
            .collect::<Vec<_>>(),
        [false, true]
    );
    assert!(duplicated[1].1.rolling_start);
    // Leaving the untouched copy asks nothing.
    setup::back(&mut menu);
    assert!(!menu.modals.season_discard);
    assert_eq!(menu.screen, setup::Screen::Seasons);
}

#[test]
fn season_templates_roundtrip_rounds_name_roster_and_rules_without_statistics() {
    let fixture = Fixture::new();
    let mut menu = menu(&fixture);
    let points = reverserally_engine::settings::Points {
        positions: std::array::from_fn(|i| (24 - i) as u32),
        fastest_lap: 7,
        lead_lap: 17,
        most_laps_led: 23,
        pole: 29,
    };
    menu.preferences.as_mut().unwrap().preferences.points = points;
    act(&mut menu, Edit::RaceStart(Some(1)));
    menu.drivers[0].statistics.epoch = 12;
    menu.drivers[1].skill = Some(150);
    menu.drivers[1].pace = 9;
    menu.drivers[1].primary_color = [10, 20, 30];
    menu.modals.season_name = "Spring Cup".into();
    act(&mut menu, Edit::RaceLength(None, 2));
    act(&mut menu, Edit::Reverse(Some(0)));
    let saved = rounds(&menu);
    let defaults = menu.modals.season_defaults.unwrap();
    race_setups::act(&mut menu, race_setups::Edit::Open(true));
    race_setups::act(&mut menu, race_setups::Edit::Save);
    menu.wait_for_save();
    assert_eq!(menu.modals.season_name, "Spring Cup");
    let directory = template_directory(&menu).unwrap();
    let files = template_files(&directory).unwrap();
    assert_eq!(files.len(), 1);
    let template = Template::read(&files[0]).unwrap();
    assert_eq!(template.name, "Spring Cup");
    assert_eq!(template.default_rules, defaults);
    assert_eq!(template.races[0].rules, Some(saved[0].1));
    assert!(
        template.races[1]
            .rules
            .is_some_and(|rules| rules.rolling_start)
    );
    assert_eq!(template.points, points);
    let json = serde_json::to_value(&template).unwrap();
    assert!(json["drivers"][0].get("statistics").is_none());
    race_setups::act(&mut menu, race_setups::Edit::Close);
    // Change everything the template holds, then load it back.
    new_draft(&mut menu);
    menu.toggle_track(0);
    menu.roster = vec![0];
    menu.drivers[0].statistics.epoch = 25;
    menu.drivers[1].skill = Some(80);
    menu.drivers[1].primary_color = [1, 2, 3];
    menu.preferences.as_mut().unwrap().preferences.points = Default::default();
    race_setups::act(&mut menu, race_setups::Edit::Open(false));
    race_setups::act(&mut menu, race_setups::Edit::Choose(0));
    assert!(menu.modals.race_setups.is_none(), "{}", menu.status);
    assert_eq!(rounds(&menu), saved);
    assert_eq!(menu.modals.season_defaults, Some(defaults));
    assert_eq!(menu.modals.season_name, "Spring Cup");
    assert_eq!(menu.selected_tracks, [1, 0]);
    assert_eq!(menu.roster, [1, 0]);
    assert_eq!(menu.drivers[1].skill, Some(150));
    assert_eq!(menu.drivers[1].primary_color, [10, 20, 30]);
    assert_eq!(menu.drivers[0].statistics.epoch, 25);
    let game = &menu.preferences.as_ref().unwrap().preferences;
    assert_eq!(game.points, points);
    assert!(races(&menu)[1].rules.rolling_start && races(&menu)[1].custom);
}

#[test]
fn season_template_errors_change_nothing() {
    let fixture = Fixture::new();
    let mut menu = menu(&fixture);
    act(&mut menu, Edit::Reverse(Some(0)));
    let template = capture_template(&menu, "Valid").unwrap();
    let directory = template_directory(&menu).unwrap();
    fs::create_dir_all(&directory).unwrap();
    for missing in ["profile", "car", "track", "palette", "schema", "distance"] {
        let mut invalid = template.clone();
        match missing {
            "profile" => invalid.drivers[0].id = "missing-profile".into(),
            "car" => invalid.drivers[0].car = fixture.0.join("missing.car"),
            "track" => invalid.races[0].track = fixture.0.join("missing.trk"),
            "palette" => invalid.palette = Some(fixture.0.join("missing.pal")),
            "schema" => {
                invalid.schema = reverserally_engine::release::Version::parse("9.0.0").unwrap()
            }
            "distance" => invalid.default_rules.laps = 0,
            _ => unreachable!(),
        }
        let path = directory.join("invalid.json");
        fs::write(&path, serde_json::to_vec(&invalid).unwrap()).unwrap();
        let before = fs::read(&path).unwrap();
        let (draft, drivers) = (rounds(&menu), menu.drivers.clone());
        race_setups::act(&mut menu, race_setups::Edit::Open(false));
        race_setups::act(&mut menu, race_setups::Edit::Choose(0));
        race_setups::act(&mut menu, race_setups::Edit::Close);
        assert_eq!(rounds(&menu), draft, "{missing}");
        assert_eq!(menu.drivers, drivers, "{missing}");
        assert_eq!(menu.roster, [1, 0], "{missing}");
        assert_eq!(fs::read(&path).unwrap(), before, "{missing}");
    }
}

#[test]
fn gr2_roster_capacity_follows_every_round() {
    let fixture = Fixture::new();
    let mut menu = menu(&fixture);
    menu.roster = (0..8).collect();
    for track in &mut menu.catalog.tracks {
        track.grid_slots = 8;
    }
    assert_eq!(menu.driver_limit(), 8);
    assert!(menu.can_start());
    capture_template(&menu, "Eight")
        .unwrap()
        .validate()
        .unwrap();
    menu.catalog.tracks[0].grid_slots = 6;
    assert_eq!(menu.driver_limit(), 6);
    assert!(!menu.can_start());
    assert!(capture_template(&menu, "Eight").is_err());
    menu.preferences
        .as_mut()
        .unwrap()
        .preferences
        .game
        .extended_starting_grid = true;
    assert_eq!(menu.driver_limit(), 24);
}
