use super::*;

fn same_control(a: &Action, b: Action) -> bool {
    match (a, b) {
        (Action::BrowseSelect(a), Action::BrowseSelect(b)) => *a == b,
        (Action::Navigate(a), Action::Navigate(b)) => *a == b,
        (Action::EditProfile(a), Action::EditProfile(b)) => {
            std::mem::discriminant(a) == std::mem::discriminant(&b)
        }
        (Action::OpenCars(a), Action::OpenCars(b))
        | (Action::Car(a), Action::Car(b))
        | (Action::CarFile(a), Action::CarFile(b)) => *a == b,
        _ => std::mem::discriminant(a) == std::mem::discriminant(&b),
    }
}

#[test]
fn multiplayer_slots_keep_one_pack_and_restore_the_offline_setup() {
    let fixture = test_fixture::Fixture::new();
    let mut menu = discovery::fixture_menu(0);
    menu.discovery = None;
    menu.catalog.cars = serde_json::from_value(serde_json::json!([
        {"path":"Cars.car","name":"General","index":0,"group":"Cars"},
        {"path":"Cars.car","name":"Rallycar","index":1,"group":"Cars"},
        {"path":"F1.car","name":"Formula 1","index":0,"group":"Cars"},
        {"path":"F1.car","name":"Formula 2","index":1,"group":"Cars"}
    ]))
    .unwrap();
    menu.driver_settings = fixture.0.join("settings/profiles");
    menu.drivers = profiles::load(&menu.driver_settings).unwrap().drivers;
    assign_default_car(&mut menu.drivers, menu.catalog.cars.first());
    menu.roster = vec![0, 3];
    let offline = menu.drivers.clone();
    menu.multiplayer_profile = Some(profiles::multiplayer::draft());
    setup::switch_mode(&mut menu, setup::Mode::Multiplayer);
    menu.screen = setup::Screen::Race;
    let mut app = app(menu);
    for _ in 0..3 {
        click(&mut app, Action::AddMultiplayerSlot);
    }
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        assert_eq!(menu.roster.len(), 4);
        assert!(
            menu.roster
                .iter()
                .skip(1)
                .all(|&i| menu.drivers[i].controller == "ai")
        );
        menu.toggle_driver(0);
        assert_eq!(menu.roster.len(), 4);
    }
    click(&mut app, Action::OpenCars(1));
    click(&mut app, Action::Car(1));
    {
        let menu = app.world().resource::<Menu>();
        assert_eq!(menu.drivers[0].car_index, 0);
        assert_eq!(menu.drivers[1].car_index, 1);
    }
    click(&mut app, Action::OpenCars(1));
    click(&mut app, Action::ChooseCarPack);
    click(&mut app, Action::CarFile(1));
    click(&mut app, Action::Car(2));
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        assert!(
            menu.roster
                .iter()
                .all(|&i| menu.drivers[i].car == std::path::Path::new("F1.car"))
        );
        let multiplayer = menu.drivers.clone();
        setup::switch_mode(&mut menu, setup::Mode::Single);
        assert_eq!(menu.drivers, offline);
        assert_eq!(menu.roster, [0, 3]);
        setup::switch_mode(&mut menu, setup::Mode::Multiplayer);
        assert_eq!(menu.drivers, multiplayer);
    }
    assert_eq!(
        profiles::read(&fixture.0.join("settings/profiles")).unwrap(),
        profiles::defaults().unwrap()
    );
}

fn app(menu: Menu) -> App {
    let mut app = App::new();
    app.insert_resource(menu)
        .init_resource::<reverserally_core::preview::State>()
        .init_resource::<ButtonInput<Key>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .add_message::<AppExit>()
        .add_systems(Update, (keyboard, buttons, paint).chain());
    app.world_mut().spawn(Window {
        focused: true,
        ..default()
    });
    app.update();
    app.update();
    app
}

fn click(app: &mut App, action: Action) {
    let entity = app
        .world_mut()
        .query::<(Entity, &Action)>()
        .iter(app.world())
        .find(|(_, a)| same_control(a, action))
        .unwrap()
        .0;
    *app.world_mut().get_mut::<Interaction>(entity).unwrap() = Interaction::Pressed;
    app.update();
    app.world_mut().resource_mut::<Menu>().wait_for_save();
    app.update();
}

fn labels(app: &mut App) -> Vec<String> {
    app.world_mut()
        .query::<&Text>()
        .iter(app.world())
        .map(|t| t.0.clone())
        .collect()
}

#[test]
fn first_multiplayer_visit_edits_a_separate_profile_and_cancel_does_not_save() {
    let fixture = test_fixture::Fixture::new();
    let directory = fixture.0.join("settings/profiles");
    let offline = profiles::load(&directory).unwrap().drivers;
    let mut menu = discovery::fixture_menu(0);
    menu.discovery = None;
    menu.screen = setup::Screen::Home;
    menu.driver_settings = directory.clone();
    menu.drivers = offline.clone();
    let mut app = app(menu);
    click(&mut app, Action::Navigate(setup::Screen::Multiplayer));
    assert!(
        app.world()
            .resource::<Menu>()
            .modals
            .profile_editor
            .is_some()
    );
    click(&mut app, Action::EditProfile(EditAction::Cancel));
    assert!(!directory.join("multiplayer.json").exists());
    click(&mut app, Action::Navigate(setup::Screen::Race));
    assert!(
        app.world()
            .resource::<Menu>()
            .modals
            .profile_editor
            .is_some()
    );
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        let draft = &mut menu.modals.profile_editor.as_mut().unwrap().draft;
        draft.name = "AI 1".into(); // Offline names do not constrain multiplayer identity.
        draft.short_name = "NET".into();
        draft.primary_color = [10, 20, 30];
        draft.secondary_color = [40, 50, 60];
    }
    click(&mut app, Action::EditProfile(EditAction::Save));
    let profile = profiles::multiplayer::read(&directory).unwrap().unwrap();
    assert_eq!(profile.name, "AI 1");
    assert_eq!(profile.primary_color, [10, 20, 30]);
    assert_eq!(profiles::read(&directory).unwrap(), offline);
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        profile_editor::enter_multiplayer(&mut menu);
        assert!(menu.modals.profile_editor.is_none());
    }
    click(&mut app, Action::EditMultiplayerProfile);
    assert_eq!(
        app.world()
            .resource::<Menu>()
            .modals
            .profile_editor
            .as_ref()
            .unwrap()
            .draft,
        profile
    );
}

#[test]
fn private_invitation_dialog_blocks_background_actions_and_returns_to_browser() {
    let mut app = app(discovery::fixture_menu(1));
    click(&mut app, Action::BrowseSelect(0));
    click(&mut app, Action::Lan);
    assert!(app.world().resource::<Menu>().modals.lan_open);
    assert!(labels(&mut app).contains(&"Join private race".into()));
    // Simulate a background event while the modal is open.
    click(&mut app, Action::BrowseClose);
    assert!(app.world().resource::<Menu>().discovery.is_some());
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        menu.modals.lan_address = "invalid invitation".into();
        menu.dirty = true;
    }
    app.update();
    click(&mut app, Action::LanJoin);
    assert!(app.world().resource::<Menu>().modals.lan_open);
    assert!(app.world().resource::<Menu>().discovery.is_some());
    assert!(!app.world().resource::<Menu>().status.is_empty());
    app.world_mut()
        .resource_mut::<ButtonInput<Key>>()
        .press(Key::Escape);
    app.update();
    assert!(!app.world().resource::<Menu>().modals.lan_open);
    assert!(app.world().resource::<Menu>().discovery.is_some());
    assert!(app.world().resource::<Menu>().pending.is_none());
}

#[test]
fn lobby_picker_owns_input_and_escape_keeps_the_lobby_and_readiness() {
    let mut menu = lobby::fixture_menu(false, true);
    lobby::cars::ready_fixture(&mut menu);
    let mut app = app(menu);
    assert_eq!(
        app.world_mut()
            .query::<&Action>()
            .iter(app.world())
            .filter(|a| matches!(a, Action::LobbyCars))
            .count(),
        1
    );
    click(&mut app, Action::LobbyCars);
    assert!(app.world().resource::<Menu>().modals.car_dropdown);
    click(&mut app, Action::LobbyReady);
    click(&mut app, Action::LobbyLeave);
    assert!(lobby::cars::fixture_member(app.world().resource::<Menu>()).ready);
    let leave = app
        .world_mut()
        .query::<(Entity, &Action)>()
        .iter(app.world())
        .find(|(_, a)| matches!(a, Action::LobbyLeave))
        .unwrap()
        .0;
    *app.world_mut().get_mut::<Interaction>(leave).unwrap() = Interaction::None;
    app.update();
    *app.world_mut().get_mut::<Interaction>(leave).unwrap() = Interaction::Pressed;
    app.world_mut()
        .resource_mut::<ButtonInput<Key>>()
        .press(Key::Escape);
    app.update();
    assert!(!app.world().resource::<Menu>().modals.car_dropdown);
    assert!(app.world().resource::<Menu>().lobby.is_some());
    click(&mut app, Action::LobbyCars);
    click(&mut app, Action::Car(1));
    let menu = app.world().resource::<Menu>();
    assert!(!menu.modals.car_dropdown);
    assert!(lobby::cars::fixture_member(menu).car.is_some());
}
