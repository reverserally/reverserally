//! Rebuild the menu inventory off-thread without reloading profiles or race settings.
use super::*;

/// `quiet` lists files the editor saved, from any screen and without notices.
pub fn start(menu: &mut Menu, quiet: bool) -> Result<()> {
    if !quiet {
        ensure!(
            menu.screen == setup::Screen::Home,
            "Return to the main menu first"
        );
        ensure!(menu.lobby.is_none(), "Leave the multiplayer lobby first");
    }
    if menu.assets_busy() {
        return Ok(());
    }
    let args = menu
        .preferences
        .clone()
        .context("Menu preferences are unavailable")?;
    menu.asset_refresh = Some(reverserally_core::loading::Task::spawn(move || {
        launch::read_catalog(&args)
    })?);
    menu.quiet_refresh = quiet;
    if !quiet {
        menu.asset_notice("Refresh assets", "Finding cars and tracks...");
    }
    Ok(())
}

pub fn poll(mut menu: ResMut<Menu>) {
    let Some(result) = menu.asset_refresh.as_ref().and_then(|task| task.poll()) else {
        return;
    };
    menu.asset_refresh = None;
    let quiet = std::mem::take(&mut menu.quiet_refresh);
    match result {
        Ok(catalog) => {
            let message = format!(
                "Assets refreshed: {} cars, {} tracks, {} warnings.",
                catalog.cars.len(),
                catalog.tracks.len(),
                catalog.warnings.len()
            );
            replace(&mut menu, catalog);
            if !quiet {
                menu.asset_notice("Refresh assets", message);
            }
        }
        Err(error) => {
            let message = format!("Cannot refresh assets: {error:#}");
            eprintln!("{message}");
            menu.asset_notice("Refresh assets", message);
        }
    }
    menu.dirty = true;
}

pub fn replace(menu: &mut Menu, catalog: Catalog) {
    let mapping: Vec<_> = menu
        .catalog
        .tracks
        .iter()
        .map(|old| catalog.tracks.iter().position(|new| new.path == old.path))
        .collect();
    let removed = setup::remap_tracks(menu, &mapping);
    menu.track = menu.track.and_then(|i| mapping[i]);
    menu.car = menu.car.and_then(|i| {
        let old = &menu.catalog.cars[i];
        catalog
            .cars
            .iter()
            .position(|new| new.path == old.path && new.index == old.index)
    });
    menu.groups = catalog.groups.clone();
    menu.groups.sort();
    menu.groups.dedup();
    let groups = &menu.groups;
    menu.track_list
        .folders
        .retain(|folder| groups.contains(folder));
    let default_car = catalog.cars.iter().find(|car| car.error.is_none());
    let offline = menu.offline_drivers.as_deref().unwrap_or(&menu.drivers);
    menu.saves.deferred_profiles |= default_car.is_some()
        && offline
            .iter()
            .any(|driver| driver.car.as_os_str().is_empty());
    assign_default_car(&mut menu.drivers, default_car);
    if let Some(drivers) = &mut menu.offline_drivers {
        assign_default_car(drivers, default_car);
    }
    assign_default_car(&mut menu.multiplayer_drivers, default_car);
    menu.catalog = catalog;
    menu.catalog_revision = menu.catalog_revision.wrapping_add(1);
    menu.car_page = menu.car.unwrap_or(0) / CAR_ROWS;
    menu.modals.folder_cursor = 0;
    menu.modals.folder_scroll = 0;
    if let Some(track) = menu.track {
        track_grid::reveal(menu, track);
    }
    menu.modals.car_file = 0;
    menu.modals.car_overview_page = 0;
    menu.modals.car_file_images.clear();
    menu.modals.car_preview_image = None;
    if removed > 0 {
        menu.notify("Selected tracks removed", format!(
            "{removed} selected tracks are no longer available and were removed from race setups. Review your races and season rounds before starting."
        ));
    }
    if !menu.catalog.warnings.is_empty() {
        menu.notify("Asset warnings", menu.catalog.warnings.join("\n\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn wait(app: &mut App) {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while app.world().resource::<Menu>().asset_refresh.is_some() {
            assert!(
                std::time::Instant::now() < deadline,
                "Refresh did not complete"
            );
            app.update();
            std::thread::yield_now();
        }
    }

    #[test]
    fn refresh_button_rediscovers_added_changed_and_removed_files_without_reloading_profiles() {
        let fixture = test_fixture::Fixture::new();
        let mut args = Args::parse_from(["game"]);
        args.data_dir = Some(fixture.0.clone());
        args.cars_dir = fixture.0.join("local/cars");
        args.tracks_dir = fixture.0.join("local/tracks");
        args.additional_cars_dirs = vec![fixture.0.join("extra/cars")];
        args.additional_tracks_dirs = vec![fixture.0.join("extra/tracks")];
        for directory in [
            &args.cars_dir,
            &args.tracks_dir,
            &args.additional_cars_dirs[0],
            &args.additional_tracks_dirs[0],
        ] {
            fs::create_dir_all(directory).unwrap();
        }
        let car = args.cars_dir.join("test.car");
        let track = args.tracks_dir.join("test.trk");
        fs::copy(fixture.0.join("test.car"), &car).unwrap();
        fs::copy(fixture.0.join("test.trk"), &track).unwrap();
        let mut menu = launch::prepare_menu(&args).unwrap();
        assert_eq!(menu.catalog.tracks.len(), 1);
        assert_eq!(menu.catalog.cars.len(), 1);
        menu.selected_tracks = vec![0];
        menu.roster = vec![0];
        menu.drivers[0].name = "Unsaved name".into();
        let drivers = menu.drivers.clone();
        let settings = fs::read(fixture.0.join("settings/settings.json")).unwrap();
        fs::copy(&car, args.additional_cars_dirs[0].join("added.car")).unwrap();
        fs::create_dir(args.additional_tracks_dirs[0].join("new folder")).unwrap();
        fs::copy(
            &track,
            args.additional_tracks_dirs[0].join("new folder/added.trk"),
        )
        .unwrap();
        fs::write(&track, b"invalid edited track").unwrap();

        let mut app = App::new();
        app.insert_resource(menu)
            .init_resource::<reverserally_core::preview::State>()
            .add_message::<AppExit>()
            .add_systems(Update, (poll, buttons, paint).chain());
        app.world_mut().spawn(Window::default());
        app.update();
        let button = app
            .world_mut()
            .query::<(Entity, &Action)>()
            .iter(app.world())
            .find_map(|(e, a)| matches!(a, Action::RefreshAssets).then_some(e))
            .unwrap();
        *app.world_mut().get_mut::<Interaction>(button).unwrap() = Interaction::Pressed;
        app.update();
        assert!(app.world().resource::<Menu>().asset_refresh.is_some());
        assert!(app.world().resource::<Menu>().modals.notices[0].pending);
        assert!(
            !app.world_mut()
                .query::<&Action>()
                .iter(app.world())
                .any(|a| matches!(a, Action::RefreshAssets | Action::Navigate(_)))
        );
        wait(&mut app);
        let menu = app.world().resource::<Menu>();
        assert_eq!(menu.catalog.cars.len(), 2);
        assert_eq!(menu.catalog.tracks.len(), 2);
        assert_eq!(menu.modals.notices[0].title, "Refresh assets");
        assert_eq!(
            menu.modals.notices[0].message,
            "Assets refreshed: 2 cars, 2 tracks, 1 warnings."
        );
        assert!(!menu.modals.notices[0].pending);
        assert!(menu.groups.contains(&"new folder".into()));
        assert!(menu.race_track().unwrap().error.is_some());
        assert_eq!(menu.drivers, drivers);
        assert!(!menu.can_start());
        assert!(
            menu.modals
                .notices
                .iter()
                .any(|n| n.title == "Asset warnings")
        );
        assert_eq!(
            fs::read(fixture.0.join("settings/settings.json")).unwrap(),
            settings
        );

        fs::remove_file(track).unwrap();
        fs::remove_file(car).unwrap();
        app.world_mut()
            .resource_mut::<Menu>()
            .modals
            .notices
            .clear();
        start(&mut app.world_mut().resource_mut::<Menu>(), false).unwrap();
        wait(&mut app);
        let menu = app.world().resource::<Menu>();
        assert_eq!(menu.catalog.cars.len(), 1);
        assert_eq!(menu.catalog.tracks.len(), 1);
        assert_eq!(menu.car, None);
        assert_eq!(menu.track, None);
        assert!(menu.selected_tracks.is_empty());
        assert_eq!(menu.drivers, drivers);
        assert!(
            menu.modals
                .notices
                .iter()
                .any(|n| n.title == "Selected tracks removed")
        );
    }

    #[test]
    fn refresh_remaps_season_drafts_and_car_model_indices_by_file() {
        let mut menu = Menu {
            catalog: serde_json::from_value(serde_json::json!({
                "cars": [
                    {"path":"pack.car", "index":0, "name":"First", "group":"Cars"},
                    {"path":"pack.car", "index":3, "name":"Chosen", "group":"Cars"}
                ],
                "tracks": [
                    {"path":"removed.trk", "name":"Removed", "group":"Tracks"},
                    {"path":"single.trk", "name":"Single", "group":"Tracks"},
                    {"path":"season.trk", "name":"Season", "group":"Tracks"}
                ], "groups":["Tracks"], "warnings":[]
            }))
            .unwrap(),
            preferences: Some(Args::parse_from(["game"])),
            setup_mode: setup::Mode::Season,
            car: Some(1),
            track: Some(1),
            selected_tracks: vec![2, 0, 2],
            groups: vec!["Tracks".into()],
            ..default()
        };
        let rules = season_editor::defaults(&menu);
        menu.modals.season_races = Some(
            menu.selected_tracks
                .iter()
                .enumerate()
                .map(|(i, &track)| {
                    let mut rules = rules;
                    rules.laps = i as u32 + 1;
                    season_editor::Race {
                        track,
                        rules,
                        custom: true,
                    }
                })
                .collect(),
        );
        setup::switch_mode(&mut menu, setup::Mode::Single);
        menu.selected_tracks = vec![1];
        let catalog = Catalog {
            cars: vec![menu.catalog.cars[1].clone(), menu.catalog.cars[0].clone()],
            tracks: vec![
                menu.catalog.tracks[2].clone(),
                menu.catalog.tracks[1].clone(),
            ],
            groups: vec!["Tracks".into()],
            ..default()
        };
        replace(&mut menu, catalog);
        assert_eq!(menu.car, Some(0));
        assert_eq!(menu.selected_tracks, [1]);
        setup::switch_mode(&mut menu, setup::Mode::Season);
        assert_eq!(menu.selected_tracks, [0, 0]);
        let rounds = menu.modals.season_races.as_ref().unwrap();
        assert_eq!(
            rounds
                .iter()
                .map(|r| (r.track, r.rules.laps))
                .collect::<Vec<_>>(),
            [(0, 1), (0, 3)]
        );
    }

    #[test]
    fn failed_worker_keeps_the_catalog_and_reports_a_dismissible_error() {
        let menu = Menu {
            groups: vec!["Existing folder".into()],
            asset_refresh: Some(
                reverserally_core::loading::Task::spawn(|| anyhow::bail!("Scan failed")).unwrap(),
            ),
            ..default()
        };
        let mut app = App::new();
        app.insert_resource(menu).add_systems(Update, poll);
        wait(&mut app);
        let menu = app.world().resource::<Menu>();
        assert_eq!(menu.groups, ["Existing folder"]);
        assert_eq!(menu.modals.notices[0].title, "Refresh assets");
        assert!(menu.modals.notices[0].message.contains("Scan failed"));
        assert!(!menu.modals.notices[0].pending);
        assert_eq!(menu.modals.notices.len(), 1);
    }
}
