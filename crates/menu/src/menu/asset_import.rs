//! Android document selection followed by background admission and catalog refresh.
use super::*;
use reverserally_engine::asset_import::{self as importer, Source};

pub enum State {
    Picking,
    Importing(reverserally_core::loading::Task<Outcome>),
}

pub struct Outcome {
    message: Result<String>,
    catalog: Result<Catalog>,
    assets: Result<Args>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    #[serde(default)]
    cancelled: bool,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    files: Vec<Source>,
}

pub fn start(menu: &mut Menu) -> Result<()> {
    ensure!(menu.android_app(), "Asset selection requires Android");
    ensure!(
        menu.screen == setup::Screen::Home && menu.lobby.is_none(),
        "Return to the main menu first"
    );
    ensure!(!menu.assets_busy(), "Wait for the current asset operation");
    #[cfg(target_os = "android")]
    reverserally_core::android::documents::begin()?;
    #[cfg(not(target_os = "android"))]
    anyhow::bail!("Android Files picker is unavailable on this platform");
    #[cfg(target_os = "android")]
    {
        menu.asset_import = Some(State::Picking);
        menu.asset_notice("Asset import", "Reading selected files...");
        Ok(())
    }
}

fn process(menu: &mut Menu, selection: Result<Selection>) -> Result<()> {
    let mut args = menu
        .preferences
        .clone()
        .context("Menu preferences are unavailable")?;
    menu.asset_import = Some(State::Importing(reverserally_core::loading::Task::spawn(
        move || {
            let message = (|| -> Result<String> {
                let selection = selection?;
                if selection.cancelled {
                    return Ok("Asset selection cancelled.".into());
                }
                if let Some(error) = selection.error {
                    anyhow::bail!("{error}");
                }
                let root = args
                    .asset_root
                    .as_ref()
                    .context("Missing private asset directory")?;
                Ok(importer::import(root, &selection.files)?.to_string())
            })();
            #[cfg(target_os = "android")]
            let message = match reverserally_core::android::documents::finish() {
                Ok(()) => message,
                Err(error) => message.and_then(|message| anyhow::bail!("{message}\n{error:#}")),
            };
            // Publication can fail after some files succeeded. Always rescan.
            let catalog = launch::read_catalog(&args);
            let assets = reverserally_core::android::assets::refresh(&mut args).map(|_| args);
            Ok(Outcome {
                message,
                catalog,
                assets,
            })
        },
    )?));
    menu.asset_notice("Asset import", "Importing assets...");
    Ok(())
}

pub fn poll(
    mut menu: ResMut<Menu>,
    mut editor: Option<ResMut<crate::options::Editor>>,
    mut preview: Option<ResMut<reverserally_core::preview::State>>,
) {
    let Some(state) = &menu.asset_import else {
        return;
    };
    match state {
        State::Picking => {
            #[cfg(target_os = "android")]
            let result = reverserally_core::android::documents::poll();
            #[cfg(not(target_os = "android"))]
            let result: Result<Option<String>> = Ok(None);
            let selection = match result {
                Ok(None) => return,
                Ok(Some(json)) => {
                    if json.len() > 2 * 1024 * 1024 {
                        Err(anyhow::anyhow!("Oversized document selection"))
                    } else {
                        serde_json::from_str(&json).context("Invalid document selection")
                    }
                }
                Err(error) => Err(error),
            };
            if let Err(error) = process(&mut menu, selection) {
                // Best-effort cleanup of the private copies; the import error is reported.
                #[cfg(target_os = "android")]
                let _ = reverserally_core::android::documents::finish();
                menu.asset_import = None;
                let message = format!("Cannot start asset import: {error:#}");
                eprintln!("{message}");
                menu.asset_notice("Asset import", message);
            }
        }
        State::Importing(task) => {
            let Some(outcome) = task.poll() else {
                return;
            };
            menu.asset_import = None;
            match outcome {
                Ok(outcome) => {
                    let mut messages = Vec::new();
                    match outcome.assets {
                        Ok(args) => {
                            if let Some(editor) = editor.as_mut() {
                                editor.effective = Some(args.clone());
                            }
                            if let Some(preview) = preview.as_mut() {
                                preview.config.palette = args.preview_palette();
                            }
                            menu.preferences = Some(args);
                        }
                        Err(error) => {
                            messages.push(format!("Cannot select imported assets: {error:#}"));
                        }
                    }
                    match outcome.catalog {
                        Ok(catalog) => asset_refresh::replace(&mut menu, catalog),
                        Err(error) => {
                            messages.push(format!("Cannot refresh imported assets: {error:#}"));
                        }
                    }
                    match outcome.message {
                        Ok(message) => {
                            let message = if menu
                                .preferences
                                .as_ref()
                                .is_some_and(|args| args.palette.is_none())
                            {
                                format!("{message} Import a .pal palette before driving.")
                            } else {
                                message
                            };
                            messages.insert(0, message);
                        }
                        Err(error) => {
                            messages.insert(0, format!("Cannot import assets: {error:#}"))
                        }
                    }
                    let message = messages.join("\n\n");
                    eprintln!("{message}");
                    menu.asset_notice("Asset import", message);
                }
                Err(error) => {
                    let message = format!("Asset import worker failed: {error:#}");
                    eprintln!("{message}");
                    menu.asset_notice("Asset import", message);
                }
            }
            menu.dirty = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_android_install_starts_empty_then_imports_and_drives_without_restarting() {
        let fixture = reverserally_core::android::tests::Fixture::empty();
        let args = reverserally_core::android::app_configuration(fixture.0.clone()).unwrap();
        let mut menu = launch::prepare_menu(&args).unwrap();
        assert!(menu.catalog.cars.is_empty() && menu.catalog.tracks.is_empty());
        assert!(menu.catalog.warnings.is_empty());
        assert!(!menu.can_start());
        assert!(menu.status.contains("Add assets"));
        assert!(!menu.status.contains("Settings > Files"));
        let identities: Vec<_> = menu.drivers.iter().map(|d| d.id.clone()).collect();
        let settings = fs::read(args.settings_file.as_ref().unwrap()).unwrap();
        menu.modals.notices.clear();
        let source = std::path::PathBuf::from(env!("GAME_ROOT")).join("assets");
        let files = [
            reverserally_engine::android_bundle::DEFAULT_CAR,
            reverserally_engine::android_bundle::DEFAULT_TRACK,
        ]
        .iter()
        .map(|name| {
            let path = source.join(name);
            Source {
                name: path.file_name().unwrap().to_str().unwrap().into(),
                path,
            }
        })
        .collect();
        process(&mut menu, Ok(Selection { files, ..default() })).unwrap();
        let mut app = App::new();
        app.insert_resource(menu).add_systems(Update, poll);
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        while app.world().resource::<Menu>().assets_busy() {
            assert!(
                std::time::Instant::now() < deadline,
                "Import did not complete"
            );
            app.update();
            std::thread::yield_now();
        }
        let mut menu = app.world_mut().resource_mut::<Menu>();
        assert_eq!((menu.catalog.cars.len(), menu.catalog.tracks.len()), (1, 1));
        assert!(menu.catalog.warnings.is_empty());
        assert_eq!(
            menu.drivers
                .iter()
                .map(|d| d.id.clone())
                .collect::<Vec<_>>(),
            identities
        );
        assert!(menu.drivers.iter().all(|d| !d.car.as_os_str().is_empty()));
        assert_eq!(
            fs::read(args.settings_file.as_ref().unwrap()).unwrap(),
            settings
        );
        let human = menu
            .drivers
            .iter()
            .position(|d| d.controller == "human")
            .unwrap();
        menu.toggle_driver(human);
        menu.toggle_track(0);
        assert!(!menu.can_start());
        assert!(format!("{:#}", menu.start().unwrap_err()).contains(".pal palette"));
        let path = source.join("palettes/RR/ReverseRally.pal");
        process(
            &mut menu,
            Ok(Selection {
                files: vec![Source {
                    name: "Imported palette.pal".into(),
                    path,
                }],
                ..default()
            }),
        )
        .unwrap();
        // Release the menu borrow while the import worker updates it.
        let _ = menu;
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        while app.world().resource::<Menu>().assets_busy() {
            assert!(
                std::time::Instant::now() < deadline,
                "Palette import did not complete"
            );
            app.update();
            std::thread::yield_now();
        }
        let mut menu = app.world_mut().resource_mut::<Menu>();
        assert!(menu.can_start());
        assert!(
            menu.preferences
                .as_ref()
                .unwrap()
                .palette
                .as_ref()
                .unwrap()
                .ends_with("Imported palette.pal")
        );
        menu.start().unwrap();
        reverserally_core::run_session_with(menu.pending.take().unwrap(), |mut sim, _| {
            assert!(sim.is_android_app());
            sim.advance(1, [[0; 4]; reverserally_core::bridge::MAX_PLAYERS])?;
            sim.finish("test", None)?;
            Ok(())
        })
        .unwrap();
        let reopened = launch::prepare_menu(
            &reverserally_core::android::app_configuration(fixture.0.clone()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            (reopened.catalog.cars.len(), reopened.catalog.tracks.len()),
            (1, 1)
        );
        assert_eq!(
            reopened
                .drivers
                .iter()
                .map(|d| d.id.clone())
                .collect::<Vec<_>>(),
            identities
        );
    }

    #[test]
    fn import_refreshes_android_catalog_without_changing_profiles_or_preferences() {
        let fixture = reverserally_core::android::tests::Fixture::new();
        let args = reverserally_core::android::app_configuration(fixture.0.clone()).unwrap();
        let mut menu = launch::prepare_menu(&args).unwrap();
        let drivers = menu.drivers.clone();
        let settings = fs::read(args.settings_file.as_ref().unwrap()).unwrap();
        let before = menu.catalog.tracks.len();
        process(
            &mut menu,
            Ok(Selection {
                files: vec![Source {
                    name: "New track.trk".into(),
                    path: args
                        .asset_root
                        .as_ref()
                        .unwrap()
                        .join(reverserally_engine::android_bundle::DEFAULT_TRACK),
                }],
                ..default()
            }),
        )
        .unwrap();
        assert!(menu.assets_busy());
        let notice = menu.modals.notices.front().unwrap();
        assert_eq!(notice.title, "Asset import");
        assert_eq!(notice.message, "Importing assets...");
        assert!(notice.pending);
        let mut app = App::new();
        app.insert_resource(menu).add_systems(Update, poll);
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        while app.world().resource::<Menu>().assets_busy() {
            assert!(
                std::time::Instant::now() < deadline,
                "Import did not complete"
            );
            app.update();
            std::thread::yield_now();
        }
        let menu = app.world().resource::<Menu>();
        assert_eq!(menu.catalog.tracks.len(), before + 1);
        let notice = menu.modals.notices.front().unwrap();
        assert_eq!(notice.title, "Asset import");
        assert!(notice.message.starts_with("Imported 1 file."));
        assert!(!notice.pending);
        assert_eq!(menu.modals.notices.len(), 1);
        assert_eq!(menu.drivers, drivers);
        assert_eq!(
            fs::read(args.settings_file.as_ref().unwrap()).unwrap(),
            settings
        );
        assert!(menu.preferences.as_ref().unwrap().android_app);
    }

    #[test]
    fn import_dialog_retains_import_and_refresh_failures_together() {
        let fixture = reverserally_core::android::tests::Fixture::new();
        let args = reverserally_core::android::app_configuration(fixture.0.clone()).unwrap();
        let mut menu = launch::prepare_menu(&args).unwrap();
        menu.asset_import = Some(State::Importing(
            reverserally_core::loading::Task::spawn(|| {
                Ok(Outcome {
                    message: Err(anyhow::anyhow!("Publication refused after one file")),
                    catalog: Err(anyhow::anyhow!("Catalog unreadable")),
                    assets: Err(anyhow::anyhow!("Palette unreadable")),
                })
            })
            .unwrap(),
        ));
        menu.asset_notice("Asset import", "Importing assets...");
        let mut app = App::new();
        app.insert_resource(menu).add_systems(Update, poll);
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while app.world().resource::<Menu>().assets_busy() {
            assert!(
                std::time::Instant::now() < deadline,
                "Import did not complete"
            );
            app.update();
            std::thread::yield_now();
        }
        let menu = app.world().resource::<Menu>();
        let notice = menu.modals.notices.front().unwrap();
        assert_eq!(notice.title, "Asset import");
        assert!(!notice.pending);
        for error in [
            "Publication refused after one file",
            "Catalog unreadable",
            "Palette unreadable",
        ] {
            assert!(notice.message.contains(error));
        }
        assert_eq!(menu.modals.notices.len(), 1);
    }

    #[test]
    fn cancelled_or_failed_selection_releases_menu_and_preserves_assets() {
        let fixture = reverserally_core::android::tests::Fixture::new();
        let args = reverserally_core::android::app_configuration(fixture.0.clone()).unwrap();
        let menu = launch::prepare_menu(&args).unwrap();
        let before = menu.catalog.tracks.len();
        let mut app = App::new();
        app.insert_resource(menu).add_systems(Update, poll);
        for cancelled in [true, false] {
            {
                let mut menu = app.world_mut().resource_mut::<Menu>();
                menu.asset_import = Some(State::Picking);
                assert!(menu.assets_busy());
                assert!(asset_refresh::start(&mut menu, false).is_ok());
                assert!(menu.asset_refresh.is_none());
                process(
                    &mut menu,
                    Ok(Selection {
                        cancelled,
                        error: (!cancelled).then(|| "Document provider refused access".into()),
                        ..default()
                    }),
                )
                .unwrap();
            }
            let deadline = std::time::Instant::now() + Duration::from_secs(30);
            while app.world().resource::<Menu>().assets_busy() {
                assert!(
                    std::time::Instant::now() < deadline,
                    "Import did not complete"
                );
                app.update();
                std::thread::yield_now();
            }
            let menu = app.world().resource::<Menu>();
            assert_eq!(menu.catalog.tracks.len(), before);
            let notice = menu.modals.notices.front().unwrap();
            assert_eq!(notice.title, "Asset import");
            assert!(!notice.pending);
            assert!(if cancelled {
                notice.message == "Asset selection cancelled."
            } else {
                notice.message.contains("Document provider refused access")
            });
        }
    }
}
