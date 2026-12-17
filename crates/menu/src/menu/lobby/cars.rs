//! Verified lobby pack browsing and painted roster thumbnails. No physics session.
use super::*;

#[derive(Clone, PartialEq, Eq)]
struct Appearance {
    id: String,
    name: String,
    index: u32,
    colors: reverserally_engine::assets::visual::Livery,
}

#[derive(Clone, PartialEq)]
struct Request {
    pack: lan::Asset,
    drivers: Vec<Appearance>,
    palette: Option<PathBuf>,
    data_directory: Option<PathBuf>,
    hd_options: reverserally_engine::settings::CarStyleChoice,
}
impl Request {
    fn new(screen: &Screen, local: Option<&Args>) -> Option<Self> {
        if screen.editing || screen.racing {
            return None;
        }
        let setup = screen.view.setup.as_ref()?;
        let options = local.unwrap_or(&screen.args);
        Some(Self {
            pack: setup.assets.iter().find(|a| a.kind == "car-packs")?.clone(),
            drivers: setup
                .drivers
                .iter()
                .map(|d| Appearance {
                    id: d.id.clone(),
                    name: d
                        .profile
                        .as_ref()
                        .map_or_else(|| d.name.clone(), |p| p.name.clone()),
                    index: d.car_index,
                    colors: d.profile.as_ref().map_or(
                        reverserally_engine::assets::visual::Livery {
                            primary: d.primary_color,
                            secondary: d.secondary_color,
                            helmet: d.helmet_color,
                        },
                        |p| reverserally_engine::assets::visual::Livery {
                            primary: p.primary_color,
                            secondary: p.secondary_color,
                            helmet: p.helmet_color,
                        },
                    ),
                })
                .collect(),
            palette: options.palette.clone(),
            data_directory: options.data_dir.clone(),
            hd_options: (
                options.hd_cars,
                options.default_wheel_style,
                !options.default_sd_head,
                options.hd_car_textures,
            ),
        })
    }
}

struct Loaded {
    catalog: Vec<Entry>,
    drivers: Vec<Driver>,
    previews: Vec<Option<Image>>,
}

fn load(args: &Args, request: &Request) -> Result<Loaded> {
    let roots = reverserally_core::multiplayer::asset_roots(args)?;
    let path =
        reverserally_core::multiplayer::find_asset(&roots, &request.pack, &Default::default())?;
    let bytes = assets::records::read_bounded(&path, assets::car::MAX_PACK_BYTES)?;
    ensure!(
        lan::matches_asset(&bytes, &request.pack)?,
        "Lobby car pack changed after verification"
    );
    let pack = assets::car::decode_pack(&bytes)?;
    let catalog = pack
        .iter()
        .enumerate()
        .filter(|(_, c)| c.validate_handling().is_ok())
        .map(|(index, c)| Entry {
            lap_length: 0,
            path: path.clone(),
            name: c.name.clone(),
            group: String::new(),
            index: index as u32,
            error: None,
            stats: reverserally_engine::car_performance::estimate(c),
            grid_slots: 0,
            hd: c.hd.is_some(),
            hd_wheels: false,
            hd_head: false,
            hd_texture: false,
            gr2: false,
            ai_route: true,
            pit_crews: true,
        })
        .collect::<Vec<_>>();
    let palette = assets::visual::Palette::load_in_directory(
        request.palette.as_ref().and_then(|p| p.to_str()),
        &[&path],
        request.data_directory.as_deref(),
    )
    .inspect_err(|error| eprintln!("Lobby car previews unavailable: {error:#}"))
    .ok();
    let seed = profiles::multiplayer::draft();
    let mut drivers = Vec::new();
    let mut previews = Vec::new();
    for row in &request.drivers {
        ensure!(
            catalog.iter().any(|c| c.index == row.index),
            "Lobby driver car is outside the verified pack"
        );
        let mut driver = seed.clone();
        driver.id.clone_from(&row.id);
        driver.name.clone_from(&row.name);
        driver.car = path.clone();
        driver.car_index = row.index;
        driver.primary_color = row.colors.primary;
        driver.secondary_color = row.colors.secondary;
        driver.helmet_color = row.colors.helmet;
        // Larger rosters draw compact rows without previews.
        let shown = request.drivers.len() <= super::FULL_ROWS;
        let image = palette.as_ref().filter(|_| shown).and_then(|palette| {
            profile_car_preview::Source {
                car: pack[row.index as usize].clone(),
                palette: palette.clone(),
            }
            .image(row.index, row.colors, request.hd_options)
            .inspect_err(|error| {
                eprintln!(
                    "No lobby preview of car {} in {}: {error:#}",
                    row.index,
                    path.display()
                );
            })
            .ok()
        });
        drivers.push(driver);
        previews.push(image);
    }
    Ok(Loaded {
        catalog,
        drivers,
        previews,
    })
}

#[derive(Resource, Default)]
pub struct State {
    request: Option<Request>,
    job: Option<(Request, Task<Loaded>)>,
    images: Vec<Handle<Image>>,
    complete: bool,
}

/// Release only images owned by this preview service; never scene/shared assets.
pub fn tick(
    mut menu: ResMut<Menu>,
    mut state: ResMut<State>,
    images: Option<ResMut<Assets<Image>>>,
) {
    let Some(mut images) = images else {
        return;
    };
    let request = menu
        .lobby
        .as_ref()
        .and_then(|screen| Request::new(screen, menu.preferences.as_ref()));
    if state.request != request {
        state.request = request.clone();
        state.complete = false;
        for handle in state.images.drain(..) {
            images.remove(handle.id());
        }
        if let Some(screen) = &mut menu.lobby {
            screen.car_catalog.clear();
            screen.car_drivers.clear();
            screen.car_previews.clear();
            screen.car_error = None;
            if !screen.editing {
                menu.modals.car_dropdown = false;
            }
        }
        menu.dirty = true;
    }
    if let Some((loaded, result)) = state
        .job
        .as_ref()
        .and_then(|(key, job)| job.poll().map(|r| (key.clone(), r)))
    {
        state.job = None;
        if Some(&loaded) == request.as_ref() {
            state.complete = true;
            match result {
                Ok(loaded) => {
                    if let Some(screen) = &mut menu.lobby {
                        screen.car_catalog = loaded.catalog;
                        screen.car_drivers = loaded.drivers;
                        screen.car_previews = loaded
                            .previews
                            .into_iter()
                            .map(|image| {
                                image.map(|image| {
                                    let handle = images.add(image);
                                    state.images.push(handle.clone());
                                    handle
                                })
                            })
                            .collect();
                    }
                }
                Err(error) => {
                    if let Some(screen) = &mut menu.lobby {
                        let message = format!("Lobby cars unavailable: {error:#}");
                        screen.message.clone_from(&message);
                        screen.car_error = Some(message);
                    }
                }
            }
            menu.dirty = true;
        }
    }
    if !state.complete
        && state.job.is_none()
        && let Some(request) = request
        && let Some(screen) = &menu.lobby
        && screen
            .view
            .setup
            .as_ref()
            .is_some_and(|s| s.revision == screen.checked)
    {
        let args = screen.args.clone();
        let load_request = request.clone();
        match Task::spawn(move || load(&args, &load_request)) {
            Ok(job) => state.job = Some((request, job)),
            Err(error) => {
                state.complete = true;
                if let Some(screen) = &mut menu.lobby {
                    let message = format!("Cannot load lobby cars: {error:#}");
                    screen.message.clone_from(&message);
                    screen.car_error = Some(message);
                }
                menu.dirty = true;
            }
        }
    }
}

pub fn action(menu: &mut Menu, action: Action) -> Result<()> {
    if matches!(action, Action::LobbyCars) {
        let screen = menu.lobby.as_mut().context("Lobby closed")?;
        ensure!(screen.can_choose_car(), "Wait for car pack verification");
        let driver = screen
            .picker_driver()
            .context("No assigned driver")?
            .clone();
        screen.car_picker_revision = screen.view.setup.as_ref().unwrap().revision;
        menu.open_cars(0, &driver);
    } else if menu.modals.car_dropdown {
        if let Action::Car(index) = action {
            let screen = menu.lobby.as_mut().context("Lobby closed")?;
            ensure!(screen.can_choose_car(), "Wait for car pack verification");
            let setup = screen.view.setup.as_ref().context("Missing lobby setup")?;
            ensure!(
                screen.car_picker_revision == setup.revision,
                "Lobby setup changed while choosing a car"
            );
            let car = screen
                .car_catalog
                .get(index)
                .context("Car is outside the host pack")?;
            ensure!(
                setup.cars.iter().any(|c| c.index == car.index),
                "Car is outside the host pack"
            );
            let mut status = screen.status.lock().unwrap();
            let member = status
                .lobby_control
                .member
                .as_mut()
                .context("Wait for setup verification")?;
            ensure!(
                member.revision == setup.revision,
                "Lobby setup changed while choosing a car"
            );
            member.car = Some(car.index);
            member.ready = false;
            menu.modals.car_dropdown = false;
        } else {
            menu.navigate_cars(action);
        }
    }
    menu.dirty = true;
    Ok(())
}

#[cfg(test)]
pub fn fixture_member(menu: &Menu) -> Member {
    menu.lobby
        .as_ref()
        .unwrap()
        .status
        .lock()
        .unwrap()
        .lobby_control
        .member
        .clone()
        .unwrap()
}

#[cfg(test)]
pub fn painted_fixture(host: bool, ready: bool) -> Menu {
    let mut menu = fixture_menu(host, ready);
    let screen = menu.lobby.as_mut().unwrap();
    screen.args.palette = Some(
        std::path::PathBuf::from(env!("GAME_ROOT")).join("assets/palettes/RR/ReverseRally.pal"),
    );
    menu.preferences = Some(screen.args.clone());
    let setup = screen.view.setup.as_mut().unwrap();
    setup.drivers[0].primary_color = [230, 30, 30];
    setup.drivers[1].primary_color = [30, 70, 230];
    for i in 2..4 {
        let mut ai = setup.drivers[0].clone();
        ai.id = format!("ai-{i}");
        ai.name = format!("AI {i}");
        ai.member = None;
        ai.car_index = setup.cars[i].index;
        ai.car.clone_from(&setup.cars[i].name);
        ai.primary_color = if i == 2 {
            [30, 200, 60]
        } else {
            [230, 200, 40]
        };
        setup.drivers.push(ai);
    }
    menu
}

#[cfg(test)]
pub fn ready_fixture(menu: &mut Menu) {
    let screen = menu.lobby.as_mut().unwrap();
    screen.args.palette = Some(
        std::path::PathBuf::from(env!("GAME_ROOT")).join("assets/palettes/RR/ReverseRally.pal"),
    );
    let request = Request::new(screen, None).unwrap();
    let loaded = load(&screen.args, &request).unwrap();
    screen.car_catalog = loaded.catalog;
    screen.car_drivers = loaded.drivers;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verified_pack_provides_ratings_and_individual_human_and_ai_paints() {
        let mut menu = fixture_menu(false, false);
        let screen = menu.lobby.as_mut().unwrap();
        screen.args.palette = Some(
            std::path::PathBuf::from(env!("GAME_ROOT")).join("assets/palettes/RR/ReverseRally.pal"),
        );
        let setup = screen.view.setup.as_mut().unwrap();
        setup.drivers[0].primary_color = [255, 0, 0];
        setup.drivers[0].secondary_color = [255, 255, 0];
        let mut human = profiles::multiplayer::draft();
        human.name = "Guest paint".into();
        human.primary_color = [0, 0, 255];
        human.secondary_color = [0, 255, 0];
        setup.drivers[1].profile = Some((&human).into());
        let mut ai = setup.drivers[0].clone();
        ai.id = "AI".into();
        ai.member = None;
        ai.name = "AI paint".into();
        ai.primary_color = [255, 255, 255];
        setup.drivers.push(ai);
        let request = Request::new(screen, None).unwrap();
        let loaded = load(&screen.args, &request).unwrap();
        assert!(loaded.catalog.len() > CAR_ROWS);
        assert_eq!(
            loaded
                .catalog
                .iter()
                .map(|c| &c.path)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            1
        );
        assert!(loaded.catalog.iter().all(|c| c.stats.is_some()));
        assert_eq!(loaded.drivers[1].name, human.name);
        assert_eq!(loaded.drivers[1].primary_color, human.primary_color);
        assert_eq!(loaded.drivers[2].primary_color, [255, 255, 255]);
        assert!(loaded.previews.iter().all(Option::is_some));
        assert_ne!(
            loaded.previews[0].as_ref().unwrap().data,
            loaded.previews[1].as_ref().unwrap().data
        );
        assert_ne!(
            loaded.previews[0].as_ref().unwrap().data,
            loaded.previews[2].as_ref().unwrap().data
        );
    }

    #[test]
    fn picker_is_limited_to_local_slot_and_host_pack_and_does_not_edit_offline_profiles() {
        let mut menu = fixture_menu(false, true);
        ready_fixture(&mut menu);
        menu.drivers = profiles::defaults().unwrap();
        let offline = menu.drivers.clone();
        let host = menu
            .lobby
            .as_ref()
            .unwrap()
            .view
            .setup
            .as_ref()
            .unwrap()
            .drivers[0]
            .clone();
        action(&mut menu, Action::LobbyCars).unwrap();
        assert!(menu.modals.car_dropdown);
        menu.navigate_cars(Action::ChooseCarPack);
        assert!(menu.modals.car_tier);
        menu.navigate_cars(Action::CarFile(999));
        assert_eq!(menu.modals.car_file, 0);
        assert_eq!(menu.car_files().len(), 1);
        assert_eq!(menu.file_cars().len(), menu.picker_cars().len());
        let index = menu.picker_cars()[1].index;
        action(&mut menu, Action::Car(1)).unwrap();
        assert!(!menu.modals.car_dropdown);
        assert_eq!(menu.drivers, offline);
        let screen = menu.lobby.as_ref().unwrap();
        let member = screen
            .status
            .lock()
            .unwrap()
            .lobby_control
            .member
            .clone()
            .unwrap();
        assert_eq!(member.car, Some(index));
        assert!(!member.ready);
        assert_eq!(screen.view.setup.as_ref().unwrap().drivers[0], host);
    }

    #[test]
    fn cancel_stale_revision_overflow_and_racing_do_not_publish_a_car_request() {
        let mut menu = fixture_menu(false, true);
        ready_fixture(&mut menu);
        action(&mut menu, Action::LobbyCars).unwrap();
        action(&mut menu, Action::CloseCars).unwrap();
        assert!(
            menu.lobby
                .as_ref()
                .unwrap()
                .status
                .lock()
                .unwrap()
                .lobby_control
                .member
                .as_ref()
                .unwrap()
                .ready
        );
        action(&mut menu, Action::LobbyCars).unwrap();
        let count = menu.picker_cars().len();
        assert!(action(&mut menu, Action::Car(count)).is_err());
        let screen = menu.lobby.as_mut().unwrap();
        screen.view.setup.as_mut().unwrap().revision += 1;
        screen.checked += 1;
        assert!(action(&mut menu, Action::Car(1)).is_err());
        let screen = menu.lobby.as_mut().unwrap();
        screen.view.setup.as_mut().unwrap().starting = true;
        assert!(action(&mut menu, Action::LobbyCars).is_err());
        assert!(fixture_member(&menu).car.is_none());
        assert!(fixture_member(&menu).ready);
    }

    #[test]
    fn leaving_lobby_releases_only_roster_images_and_discards_pending_results() {
        let mut app = App::new();
        let mut menu = fixture_menu(false, false);
        menu.lobby.as_mut().unwrap().args.palette = Some(
            std::path::PathBuf::from(env!("GAME_ROOT")).join("assets/palettes/RR/ReverseRally.pal"),
        );
        app.insert_resource(menu)
            .init_resource::<State>()
            .init_resource::<Assets<Image>>()
            .add_systems(Update, tick);
        let shared = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .add(Image::default());
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.world().resource::<State>().images.len() != 2 {
            assert!(Instant::now() < deadline, "Roster previews did not finish");
            app.update();
            std::thread::sleep(Duration::from_millis(1));
        }
        let ids: Vec<_> = app
            .world()
            .resource::<State>()
            .images
            .iter()
            .map(|h| h.id())
            .collect();
        app.world_mut().resource_mut::<Menu>().lobby = None;
        app.update();
        let images = app.world().resource::<Assets<Image>>();
        assert!(images.get(&shared).is_some());
        assert!(ids.iter().all(|id| images.get(*id).is_none()));
        assert!(app.world().resource::<State>().request.is_none());
        app.insert_resource(painted_fixture(false, false));
        app.update();
        assert!(app.world().resource::<State>().job.is_some());
        app.world_mut().resource_mut::<Menu>().lobby = None;
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.world().resource::<State>().job.is_some() {
            assert!(
                Instant::now() < deadline,
                "Old preview worker did not finish"
            );
            app.update();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(app.world().resource::<State>().images.is_empty());
        assert_eq!(app.world().resource::<Assets<Image>>().len(), 1);
    }
}
