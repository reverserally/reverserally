use super::*;
use reverserally_core::test_fixture::Fixture;
use reverserally_engine::ai_skills::{BaselineMode, CatchUp};

fn race_menu(fixture: &Fixture) -> Menu {
    let mut menu = super::super::tests::menu(fixture);
    single(&mut menu);
    let settings_file = fixture.0.join("race-settings.json");
    reverserally_engine::settings::load(&settings_file, true).unwrap();
    menu.preferences.as_mut().unwrap().settings_file = Some(settings_file);
    menu.driver_settings = fixture.0.join("profiles");
    menu.save_drivers().unwrap();
    menu
}

/// Race setup with Track B then Track A selected and no season draft.
fn single(menu: &mut Menu) {
    menu.setup_mode = setup::Mode::Single;
    menu.modals.season_races = None;
    menu.modals.season_defaults = None;
    menu.screen = setup::Screen::Race;
}

fn game(menu: &mut Menu) -> &mut reverserally_engine::settings::Game {
    &mut menu.preferences.as_mut().unwrap().preferences.game
}

fn saved_settings(menu: &Menu) -> reverserally_engine::settings::GameSettings {
    let file = menu.preferences.as_ref().unwrap().settings_file.clone();
    reverserally_engine::settings::read(&file.unwrap()).unwrap()
}

fn notice(menu: &Menu) -> String {
    menu.modals
        .race_setups
        .as_ref()
        .map_or_else(String::new, |dialog| dialog.notice.clone())
}

fn save(menu: &mut Menu, name: &str) {
    menu.wait_for_save();
    act(menu, Edit::Open(true));
    assert!(menu.modals.race_setups.as_ref().unwrap().typing);
    menu.modals.race_setups.as_mut().unwrap().name = name.into();
    act(menu, Edit::Save);
    menu.wait_for_save();
    assert!(notice(menu).contains(name), "{}", notice(menu));
    act(menu, Edit::Close);
    assert!(menu.modals.race_setups.is_none());
}

fn open_load(menu: &mut Menu, name: &str) -> usize {
    menu.wait_for_save();
    act(menu, Edit::Open(false));
    menu.modals
        .race_setups
        .as_ref()
        .unwrap()
        .entries
        .iter()
        .position(|e| e.name.as_deref() == Some(name))
        .unwrap()
}

fn load_named(menu: &mut Menu, name: &str) {
    let i = open_load(menu, name);
    act(menu, Edit::Choose(i));
    assert!(menu.modals.race_setups.is_none(), "{}", notice(menu));
    menu.wait_for_save();
}

#[test]
fn race_setups_switch_rosters_cars_rules_tracks_ai_and_practice() {
    let fixture = Fixture::new();
    let mut menu = race_menu(&fixture);
    let game_a = game(&mut menu);
    game_a.rewind = true;
    game_a.reverse_track = true;
    game_a.ai_dynamic_baseline_mode = BaselineMode::Manual;
    game_a.ai_dynamic_baseline = 130;
    game_a.ai_catch_up = CatchUp::High;
    game_a.weather.rain_chance = 40;
    menu.laps = 5;
    menu.drivers[1].skill = Some(140);
    save(&mut menu, "Setup A");

    let game_b = game(&mut menu);
    game_b.rewind = false;
    game_b.reverse_track = false;
    game_b.ai_dynamic_baseline_mode = BaselineMode::Auto;
    game_b.ai_aggression_override = Some(3);
    menu.laps = 0;
    menu.hotlap = true;
    menu.roster = vec![0];
    menu.selected_tracks = vec![0];
    menu.drivers[1].skill = Some(90);
    save(&mut menu, "Setup B");
    let directory = template_directory(&menu).unwrap();
    assert_eq!(template_files(&directory).unwrap().len(), 2);

    load_named(&mut menu, "Setup A");
    assert_eq!(menu.selected_tracks, [1, 0]);
    assert_eq!(menu.track, Some(1));
    assert_eq!(menu.roster, [1, 0]);
    assert_eq!(
        (menu.distance, menu.laps, menu.hotlap),
        (RaceDistance::Laps, 5, false)
    );
    assert_eq!(menu.drivers[1].skill, Some(140));
    assert_eq!(menu.modals.race_setup_name, "Setup A");
    let loaded = game(&mut menu).clone();
    assert!(loaded.rewind && loaded.reverse_track);
    assert_eq!(
        (loaded.ai_dynamic_baseline_mode, loaded.ai_dynamic_baseline),
        (BaselineMode::Manual, 130)
    );
    assert_eq!(loaded.ai_catch_up, CatchUp::High);
    assert_eq!(loaded.ai_aggression_override, None);
    assert_eq!(loaded.weather.rain_chance, 40);
    // Loading publishes race setup and the roster's profiles like edits.
    let saved = saved_settings(&menu);
    assert_eq!(saved.game.race_laps, 5);
    assert!(saved.game.rewind && saved.game.reverse_track);
    assert_eq!(saved.game.ai_dynamic_baseline, 130);
    assert_eq!(saved.game.weather.rain_chance, 40);
    assert_eq!(
        profiles::read_one(&menu.driver_settings.join("default-02.json"))
            .unwrap()
            .skill,
        Some(140)
    );

    load_named(&mut menu, "Setup B");
    assert_eq!(menu.selected_tracks, [0]);
    assert_eq!(menu.roster, [0]);
    assert_eq!((menu.laps, menu.hotlap), (0, true));
    let loaded = game(&mut menu).clone();
    assert!(!loaded.rewind && !loaded.reverse_track);
    assert_eq!(loaded.ai_dynamic_baseline_mode, BaselineMode::Auto);
    assert_eq!(loaded.ai_aggression_override, Some(3));
    // Profiles outside the saved roster keep their current values.
    assert_eq!(menu.drivers[1].skill, Some(140));
    let saved = saved_settings(&menu);
    assert_eq!((saved.game.race_laps, saved.game.hotlap), (0, true));
}

#[test]
fn saving_a_listed_name_replaces_it_and_delete_asks_twice() {
    let fixture = Fixture::new();
    let mut menu = race_menu(&fixture);
    save(&mut menu, "Setup A");
    menu.laps = 7;
    save(&mut menu, "setup a");
    let directory = template_directory(&menu).unwrap();
    let files = template_files(&directory).unwrap();
    assert_eq!(files.len(), 1);
    let template = Template::read(&files[0]).unwrap();
    assert_eq!(
        (template.name.as_str(), template.default_rules.laps),
        ("setup a", 7)
    );

    act(&mut menu, Edit::Open(true));
    assert_eq!(menu.modals.race_setups.as_ref().unwrap().name, "setup a");
    menu.modals.race_setups.as_mut().unwrap().name = "Other".into();
    act(&mut menu, Edit::Choose(0));
    assert_eq!(menu.modals.race_setups.as_ref().unwrap().name, "setup a");
    act(&mut menu, Edit::Delete(0));
    assert!(files[0].is_file());
    assert_eq!(
        menu.modals.race_setups.as_ref().unwrap().confirm_delete,
        Some(0)
    );
    act(&mut menu, Edit::Delete(0));
    assert!(!files[0].exists());
    assert!(menu.modals.race_setups.as_ref().unwrap().entries.is_empty());
    assert!(notice(&menu).contains("Deleted 'setup a'"));
}

#[test]
fn loading_takes_season_defaults_and_errors_keep_the_race_setup() {
    let fixture = Fixture::new();
    let mut menu = race_menu(&fixture);
    menu.setup_mode = setup::Mode::Season;
    ensure_draft(&mut menu);
    super::super::act(&mut menu, super::super::Edit::RaceLength(Some(0), 4));
    assert!(menu.modals.season_races.as_ref().unwrap()[0].custom);
    act(&mut menu, Edit::Open(true));
    act(&mut menu, Edit::Save);
    menu.wait_for_save();
    act(&mut menu, Edit::Close);
    single(&mut menu);
    let directory = template_directory(&menu).unwrap();
    let path = template_files(&directory).unwrap().remove(0);

    menu.laps = 9;
    menu.selected_tracks = vec![0];
    game(&mut menu).rewind = true;
    load_named(&mut menu, "My season");
    // Per-race overrides stay with seasons; race setup takes the defaults.
    assert_eq!(menu.selected_tracks, [1, 0]);
    assert_eq!(menu.laps, 3);
    assert!(!game(&mut menu).rewind);

    // Templates saved before race setup choices keep the current ones.
    let mut old = Template::read(&path).unwrap();
    old.name = "Old".into();
    old.race_setup = None;
    fs::write(
        directory.join("season-template-old.json"),
        serde_json::to_vec(&old).unwrap(),
    )
    .unwrap();
    game(&mut menu).rewind = true;
    load_named(&mut menu, "Old");
    assert!(game(&mut menu).rewind);

    let mut broken = old.clone();
    broken.name = "Broken".into();
    broken.races[1].track = fixture.0.join("missing.trk");
    fs::write(
        directory.join("season-template-broken.json"),
        serde_json::to_vec(&broken).unwrap(),
    )
    .unwrap();
    menu.laps = 9;
    menu.selected_tracks = vec![0];
    menu.roster = vec![0];
    let drivers = menu.drivers.clone();
    let i = open_load(&mut menu, "Broken");
    act(&mut menu, Edit::Choose(i));
    assert!(notice(&menu).contains("missing.trk"), "{}", notice(&menu));
    assert_eq!(
        (menu.laps, &menu.selected_tracks, &menu.roster),
        (9, &vec![0], &vec![0])
    );
    assert_eq!(menu.drivers, drivers);
    assert!(!menu.saves_pending());
}
