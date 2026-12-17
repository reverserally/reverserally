//! Driver additions and profile management share a controller-filtered browser.
use super::*;
pub mod touch;

pub const ROWS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Human,
    Ai,
}

impl Kind {
    fn controller(self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::Ai => "ai",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Add,
    Manage,
    /// Every profile for editing and statistics, including drivers already
    /// in the race; adding still skips those. Android's Drivers entry.
    Profiles,
}

pub struct State {
    filter: Option<Kind>,
    /// Shown folder: `None` for all folders, `Some("")` for profiles in none.
    folder: Option<String>,
    mode: Mode,
    opener: Option<Kind>,
    pub profile: Option<usize>,
}

impl State {
    fn entries(&self, menu: &Menu) -> Vec<usize> {
        listed(menu, self.filter, self.folder.as_deref(), self.mode)
    }
}

/// The browser's list of available profiles: humans, then AI, each grouped
/// by folder (profiles in none first) and alphabetical by name. Quick Add
/// takes its first entry.
fn profiles(menu: &Menu, filter: Option<Kind>, folder: Option<&str>) -> Vec<usize> {
    listed(menu, filter, folder, Mode::Add)
}

/// The profiles a browser in `mode` lists. Only [`Mode::Profiles`] also
/// lists drivers that cannot be added now.
pub fn listed(menu: &Menu, filter: Option<Kind>, folder: Option<&str>, mode: Mode) -> Vec<usize> {
    let candidates = if mode == Mode::Profiles {
        (0..menu.drivers.len()).collect()
    } else {
        menu.available_profiles()
    };
    let mut entries: Vec<_> = candidates
        .into_iter()
        .filter(|&i| {
            let driver = &menu.drivers[i];
            filter.is_none_or(|kind| driver.controller == kind.controller())
                && folder.is_none_or(|folder| driver.folder == folder)
        })
        .collect();
    order(&menu.drivers, &mut entries);
    entries
}

pub(crate) fn human_profiles(drivers: &[Driver]) -> Vec<usize> {
    let mut entries: Vec<_> = (0..drivers.len())
        .filter(|&i| drivers[i].controller == "human")
        .collect();
    order(drivers, &mut entries);
    entries
}

fn order(drivers: &[Driver], entries: &mut [usize]) {
    entries.sort_by_cached_key(|&i| {
        let driver = &drivers[i];
        (
            driver.controller != "human",
            !driver.folder.is_empty(),
            name_key(&driver.folder),
            // Folders differing only in case stay apart.
            driver.folder.clone(),
            name_key(&driver.name),
            i,
        )
    });
}

/// The folders the filter steps through after All folders: "" for profiles
/// in none, when any profile has a folder, then each folder by name.
pub fn folders(menu: &Menu) -> Vec<String> {
    let mut named: Vec<_> = menu
        .drivers
        .iter()
        .map(|d| d.folder.as_str())
        .filter(|f| !f.is_empty())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(str::to_owned)
        .collect();
    if named.is_empty() {
        return named;
    }
    named.sort_by_cached_key(|f| name_key(f));
    if menu.drivers.iter().any(|d| d.folder.is_empty()) {
        named.insert(0, String::new());
    }
    named
}

pub fn folder_label(folder: Option<&str>) -> &str {
    match folder {
        None => "All folders",
        Some("") => "No folder",
        Some(folder) => folder,
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum NamePart {
    /// Digits without leading zeros, ordered by length and then value.
    Number(usize, String),
    Text(String),
}

/// Ignores case and reads digit runs as numbers, so "AI 2" precedes "AI 10".
fn name_key(name: &str) -> Vec<NamePart> {
    let mut parts = Vec::new();
    let mut rest = name;
    while let Some(first) = rest.chars().next() {
        let digits = first.is_ascii_digit();
        let end = rest
            .find(|c: char| c.is_ascii_digit() != digits)
            .unwrap_or(rest.len());
        let (run, tail) = rest.split_at(end);
        parts.push(if digits {
            let value = run.trim_start_matches('0');
            NamePart::Number(value.len(), value.into())
        } else {
            NamePart::Text(run.to_lowercase())
        });
        rest = tail;
    }
    parts
}

pub fn open(menu: &mut Menu, mode: Mode) {
    let profile = listed(menu, None, None, mode).first().copied();
    menu.modals.driver_picker = Some(State {
        filter: None,
        folder: None,
        mode,
        opener: None,
        profile,
    });
    menu.dirty = true;
}

/// Whether the race has room for this profile and it is not racing yet.
pub fn addable(menu: &Menu, profile: usize) -> bool {
    menu.roster.len() < menu.driver_limit() && menu.available_profiles().contains(&profile)
}

pub fn can_add(menu: &Menu, kind: Kind) -> bool {
    menu.roster.len() < menu.driver_limit() && !profiles(menu, Some(kind), None).is_empty()
}

/// Adds the first profile the browser lists for a kind.
pub fn quick_add(menu: &mut Menu, kind: Kind) {
    if menu.roster.len() < menu.driver_limit()
        && let Some(profile) = profiles(menu, Some(kind), None).first().copied()
    {
        menu.toggle_driver(profile);
        menu.dirty = true;
    }
}

pub fn choose(menu: &mut Menu, kind: Kind) {
    open(menu, Mode::Add);
    let profile = profiles(menu, Some(kind), None).first().copied();
    let picker = menu.modals.driver_picker.as_mut().unwrap();
    picker.filter = Some(kind);
    picker.opener = Some(kind);
    picker.profile = profile;
}

pub fn handles(action: Action) -> bool {
    matches!(
        action,
        Action::DriverPickerKind(_)
            | Action::DriverPickerFolder(_)
            | Action::AddListedDrivers
            | Action::PickDriver(_)
            | Action::BrowseDrivers(_)
            | Action::DriverPickerPage(_)
            | Action::AddDriverProfile(_)
            | Action::AddPickedDriver
            | Action::NewPickerProfile
            | Action::EditPickedProfile
            | Action::ShowPickedDriverInfo
            | Action::CloseDriverPicker
            | Action::DismissDriverPicker
    )
}

pub fn act(menu: &mut Menu, action: Action) {
    let Some(picker) = &menu.modals.driver_picker else {
        return;
    };
    let filter = picker.filter;
    let folder = picker.folder.clone();
    let mode = picker.mode;
    let opener = picker.opener;
    let entries = picker.entries(menu);
    let current = picker
        .profile
        .and_then(|i| entries.iter().position(|&p| p == i))
        .unwrap_or(0);
    match action {
        Action::DriverPickerKind(kind) => {
            let filter = kind.filter(|kind| Some(*kind) != filter);
            let profile = listed(menu, filter, folder.as_deref(), mode)
                .first()
                .copied();
            let picker = menu.modals.driver_picker.as_mut().unwrap();
            picker.filter = filter;
            picker.profile = profile;
        }
        Action::DriverPickerFolder(delta) => {
            let folders = folders(menu);
            // Position 0 is All folders; each folder follows it.
            let at = folder
                .as_ref()
                .and_then(|f| folders.iter().position(|g| g == f))
                .map_or(0, |i| i + 1);
            let folder = match page(at, delta, folders.len() + 1, 1) {
                0 => None,
                i => Some(folders[i - 1].clone()),
            };
            let profile = listed(menu, filter, folder.as_deref(), mode)
                .first()
                .copied();
            let picker = menu.modals.driver_picker.as_mut().unwrap();
            picker.folder = folder;
            picker.profile = profile;
        }
        Action::NewPickerProfile => {
            profile_editor::open(menu, None);
            if filter == Some(Kind::Ai) {
                profile_editor::act(menu, EditAction::Controller);
            }
            if let Some(editor) = &mut menu.modals.profile_editor {
                editor.draft.folder = folder.unwrap_or_default();
            }
        }
        Action::EditPickedProfile => {
            if let Some(profile) = picker.profile.filter(|i| entries.contains(i)) {
                profile_editor::open(menu, Some(profile));
            }
        }
        Action::ShowPickedDriverInfo => {
            if let Some(profile) = picker.profile.filter(|i| entries.contains(i)) {
                menu.show_driver_stats(profile);
            }
        }
        Action::CloseDriverPicker | Action::DismissDriverPicker => {
            menu.modals.driver_picker = None;
            // Roster additions change the setup's control indices. Restore the opener.
            if let Some(index) = menu
                .setup_actions
                .iter()
                .position(|c| match c.action {
                    Action::QuickAddDriver(kind) if mode == Mode::Add => {
                        opener.is_none_or(|opener| kind == opener)
                    }
                    Action::OpenDriverPicker(m) => m == mode,
                    _ => false,
                })
                .or_else(|| {
                    menu.setup_actions
                        .iter()
                        .position(|c| matches!(c.action, Action::OpenDriverPicker(Mode::Manage)))
                })
            {
                setup::focus_control(menu, index);
            }
        }
        Action::PickDriver(i) if entries.contains(&i) => {
            menu.modals.driver_picker.as_mut().unwrap().profile = Some(i);
        }
        Action::BrowseDrivers(delta) if !entries.is_empty() => {
            let next = page(current, delta, entries.len(), 1);
            menu.modals.driver_picker.as_mut().unwrap().profile = Some(entries[next]);
        }
        Action::DriverPickerPage(delta) if !entries.is_empty() => {
            let next_page = page(current / ROWS, delta, entries.len(), ROWS);
            menu.modals.driver_picker.as_mut().unwrap().profile = Some(entries[next_page * ROWS]);
        }
        Action::AddPickedDriver if menu.roster.len() < menu.driver_limit() => {
            if let Some(&profile) = entries.get(current) {
                act(menu, Action::AddDriverProfile(profile));
            }
        }
        Action::AddDriverProfile(profile)
            if addable(menu, profile) && entries.contains(&profile) =>
        {
            menu.toggle_driver(profile);
            settle(menu, current);
        }
        Action::AddListedDrivers if menu.roster.len() < menu.driver_limit() => {
            for profile in entries {
                if menu.roster.len() >= menu.driver_limit() {
                    break;
                }
                // Profiles also lists drivers already racing, and adding one
                // human can rule out the rest on Android.
                if addable(menu, profile) {
                    menu.toggle_driver(profile);
                }
            }
            settle(menu, current);
        }
        _ => (),
    }
    menu.dirty = true;
}

/// After additions, widen a type filter that lists nothing more and keep the
/// selection, or the row at `current`.
fn settle(menu: &mut Menu, current: usize) {
    let picker = menu.modals.driver_picker.as_ref().unwrap();
    let selected = picker.profile;
    let folder = picker.folder.clone();
    let remaining = picker.entries(menu);
    let filter = picker.filter.filter(|_| !remaining.is_empty());
    let remaining = listed(menu, filter, folder.as_deref(), picker.mode);
    let picker = menu.modals.driver_picker.as_mut().unwrap();
    picker.filter = filter;
    picker.profile = selected.filter(|i| remaining.contains(i)).or_else(|| {
        remaining
            .get(current.min(remaining.len().saturating_sub(1)))
            .copied()
    });
}

/// Reconcile the filtered list after creating, editing or deleting a profile.
/// A folder no profile is in any more, or one the preferred profile left,
/// shows all folders again.
pub fn refresh(menu: &mut Menu, preferred: Option<usize>) {
    let Some(picker) = &menu.modals.driver_picker else {
        return;
    };
    let folder = picker.folder.clone().filter(|f| {
        folders(menu).contains(f)
            && preferred.is_none_or(|i| menu.drivers.get(i).is_none_or(|d| &d.folder == f))
    });
    let filtered = listed(menu, picker.filter, folder.as_deref(), picker.mode);
    let filter = picker
        .filter
        .filter(|_| !filtered.is_empty() && preferred.is_none_or(|i| filtered.contains(&i)));
    let entries = listed(menu, filter, folder.as_deref(), picker.mode);
    let selected = preferred
        .filter(|i| entries.contains(i))
        .or(picker.profile.filter(|i| entries.contains(i)))
        .or_else(|| entries.first().copied());
    let picker = menu.modals.driver_picker.as_mut().unwrap();
    picker.filter = filter;
    picker.folder = folder;
    picker.profile = selected;
}

pub fn keyboard_action(menu: &Menu, keys: &ButtonInput<Key>, shift: bool) -> Option<Action> {
    let picker = menu.modals.driver_picker.as_ref()?;
    if keys.just_pressed(Key::Escape) {
        Some(Action::CloseDriverPicker)
    } else if reverserally_core::input::menu_select(keys) {
        Some(if shift {
            Action::EditPickedProfile
        } else {
            Action::AddPickedDriver
        })
    } else if reverserally_core::input::key_just_pressed(keys, "KeyI") {
        Some(Action::ShowPickedDriverInfo)
    } else if reverserally_core::input::key_just_pressed(keys, "KeyF") {
        // The Folders shortcut steps forward, after the last back to all.
        Some(Action::DriverPickerFolder(1))
    } else if keys.just_pressed(Key::ArrowLeft)
        || keys.just_pressed(Key::ArrowRight)
        || keys.just_pressed(Key::Tab)
    {
        let backwards = keys.just_pressed(Key::ArrowLeft) || shift;
        Some(Action::DriverPickerKind(match (picker.filter, backwards) {
            (None, false) | (Some(Kind::Ai), true) => Some(Kind::Human),
            (Some(Kind::Human), false) | (None, true) => Some(Kind::Ai),
            _ => None,
        }))
    } else if keys.just_pressed(Key::ArrowUp) {
        Some(Action::BrowseDrivers(-1))
    } else if keys.just_pressed(Key::ArrowDown) {
        Some(Action::BrowseDrivers(1))
    } else {
        reverserally_core::input::menu_page_delta(keys).map(Action::DriverPickerPage)
    }
}

pub fn draw(commands: &mut Commands, root: Entity, menu: &Menu) {
    let Some(picker) = &menu.modals.driver_picker else {
        return;
    };
    let panel = modals::dismissible_panel(commands, root, Action::DismissDriverPicker);
    label(commands, panel, "Add driver", 28., 20., 25., RED);
    button(
        commands,
        panel,
        "X",
        [740., 18., 38., 36.],
        Some(Action::CloseDriverPicker),
        false,
        true,
    );
    line(commands, panel, 28., 66., 748.);
    for (kind, title, x) in [(Kind::Human, "Human", 28.), (Kind::Ai, "AI", 203.)] {
        button(
            commands,
            panel,
            title,
            [x, 80., 160., 30.],
            Some(Action::DriverPickerKind(Some(kind))),
            picker.filter == Some(kind),
            true,
        );
    }
    let folders = !folders(menu).is_empty();
    button(
        commands,
        panel,
        "<",
        [400., 80., 36., 30.],
        folders.then_some(Action::DriverPickerFolder(-1)),
        false,
        true,
    );
    button_colored(
        commands,
        panel,
        folder_label(picker.folder.as_deref()),
        [444., 80., 288., 30.],
        None,
        ButtonStyle {
            selected: false,
            outlined: false,
            color: BLUE,
        },
    );
    button(
        commands,
        panel,
        ">",
        [740., 80., 36., 30.],
        folders.then_some(Action::DriverPickerFolder(1)),
        false,
        true,
    );
    let entries = picker.entries(menu);
    let current = picker
        .profile
        .and_then(|i| entries.iter().position(|&p| p == i))
        .unwrap_or(0);
    let current_page = current / ROWS;
    label(
        commands,
        panel,
        match picker.filter {
            None => "Available profiles",
            Some(Kind::Human) => "Available humans",
            Some(Kind::Ai) => "Available AI",
        },
        28.,
        120.,
        18.,
        BLUE,
    );
    for (row, &i) in entries
        .iter()
        .skip(current_page * ROWS)
        .take(ROWS)
        .enumerate()
    {
        button(
            commands,
            panel,
            &menu.drivers[i].name,
            [28., 148. + row as f32 * 30., 260., 28.],
            Some(Action::PickDriver(i)),
            picker.profile == Some(i),
            false,
        );
        button(
            commands,
            panel,
            "Add",
            [298., 148. + row as f32 * 30., 65., 28.],
            (menu.roster.len() < menu.driver_limit()).then_some(Action::AddDriverProfile(i)),
            false,
            true,
        );
    }
    if entries.is_empty() {
        label(
            commands,
            panel,
            "No available profiles here.",
            28.,
            155.,
            16.,
            INK,
        );
    }
    button(
        commands,
        panel,
        "<",
        [28., 465., 36., 30.],
        (entries.len() > ROWS).then_some(Action::DriverPickerPage(-1)),
        false,
        true,
    );
    label(
        commands,
        panel,
        format!(
            "{} / {}",
            current_page + 1,
            entries.len().div_ceil(ROWS).max(1)
        ),
        160.,
        470.,
        17.,
        BLUE,
    );
    button(
        commands,
        panel,
        ">",
        [327., 465., 36., 30.],
        (entries.len() > ROWS).then_some(Action::DriverPickerPage(1)),
        false,
        true,
    );
    if let Some(i) = picker.profile.filter(|i| entries.contains(i)) {
        let driver = &menu.drivers[i];
        if folders {
            label(
                commands,
                panel,
                format!("Folder: {}", folder_label(Some(&driver.folder))),
                400.,
                120.,
                18.,
                BLUE,
            );
        }
        button_colored(
            commands,
            panel,
            &driver.name,
            [400., 148., 375., 40.],
            None,
            ButtonStyle {
                selected: false,
                outlined: false,
                color: BLUE,
            },
        );
        label(
            commands,
            panel,
            format!(
                "{}: {}",
                if menu.dynamic_skills() {
                    "Pace"
                } else {
                    "Skill"
                },
                driver.skill.map_or("N/A (human)".into(), |v| {
                    if menu.dynamic_skills() {
                        driver.pace.to_string()
                    } else {
                        v.to_string()
                    }
                })
            ),
            400.,
            426.,
            20.,
            INK,
        );
        label(
            commands,
            panel,
            format!(
                "Consistency: {}",
                if driver.controller == "ai" {
                    driver.consistency.to_string()
                } else {
                    "N/A (human)".into()
                }
            ),
            400.,
            456.,
            20.,
            INK,
        );
        label(
            commands,
            panel,
            format!(
                "Aggression: {}",
                if driver.controller == "ai" {
                    driver.aggression.to_string()
                } else {
                    "N/A (human)".into()
                }
            ),
            400.,
            486.,
            20.,
            INK,
        );
        let car = menu
            .catalog
            .cars
            .iter()
            .find(|c| c.path == driver.car && c.index == driver.car_index)
            .map_or("Choose a car after adding", |c| c.name.as_str());
        button_colored(
            commands,
            panel,
            car,
            [400., 385., 375., 32.],
            None,
            ButtonStyle {
                selected: false,
                outlined: false,
                color: INK,
            },
        );
        if let Some(image) = &menu.modals.car_preview_image {
            car_picker::thumbnail(commands, panel, image, [497., 195., 180., 180.]);
        } else {
            car_picker::notice(
                commands,
                panel,
                &menu.modals.car_preview_notice,
                [400., 195., 375., 140.],
            );
        }
    }
    if !menu.android_app() {
        button(
            commands,
            panel,
            "Create profile...",
            [28., 515., 235., 32.],
            Some(Action::NewPickerProfile),
            false,
            true,
        );
        button(
            commands,
            panel,
            "Edit profile...",
            [278., 515., 215., 32.],
            picker
                .profile
                .filter(|i| entries.contains(i))
                .map(|_| Action::EditPickedProfile),
            false,
            true,
        );
    }
    button(
        commands,
        panel,
        "Add all",
        [508., 515., 152., 32.],
        (!entries.is_empty() && menu.roster.len() < menu.driver_limit())
            .then_some(Action::AddListedDrivers),
        false,
        true,
    );
    button(
        commands,
        panel,
        "Done",
        [675., 515., 100., 32.],
        Some(Action::CloseDriverPicker),
        false,
        false,
    );
    let full = menu.roster.len() >= menu.driver_limit();
    label(
        commands,
        panel,
        if full {
            format!(
                "Race full ({}/{}). Remove a driver to add another.",
                menu.roster.len(),
                menu.driver_limit()
            )
        } else {
            format!(
                "Drivers in race: {} / {}",
                menu.roster.len(),
                menu.driver_limit()
            )
        },
        28.,
        565.,
        17.,
        if full { RED } else { INK },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn app(kind: Kind) -> App {
        let mut menu = Menu {
            screen: setup::Screen::Race,
            setup_component: setup::ComponentFocus::Drivers,
            preferences: Some(Args::parse_from(["game"])),
            drivers: default_drivers(None),
            roster: vec![0],
            laps: 3,
            dirty: true,
            ..default()
        };
        menu.drivers[2].controller = "human".into();
        menu.drivers[2].skill = None;
        menu.drivers[1].skill = Some(123);
        menu.drivers[1].consistency = 7;
        menu.drivers[1].aggression = 8;
        open(&mut menu, Mode::Add);
        act(&mut menu, Action::DriverPickerKind(Some(kind)));
        let mut app = App::new();
        app.insert_resource(menu)
            .init_resource::<reverserally_core::preview::State>()
            .init_resource::<ButtonInput<Key>>()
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

    fn press(app: &mut App, key: Key) {
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .reset_all();
        app.update();
    }

    fn click(app: &mut App, predicate: impl Fn(&Action) -> bool) {
        let entity = app
            .world_mut()
            .query::<(Entity, &Action)>()
            .iter(app.world())
            .find_map(|(entity, action)| predicate(action).then_some(entity))
            .unwrap();
        *app.world_mut().get_mut::<Interaction>(entity).unwrap() = Interaction::Pressed;
        app.update();
        app.world_mut().resource_mut::<Menu>().wait_for_save();
        app.update();
    }

    fn selected(app: &App) -> Option<usize> {
        app.world()
            .resource::<Menu>()
            .modals
            .driver_picker
            .as_ref()
            .unwrap()
            .profile
    }

    #[test]
    fn browser_adds_specific_drivers_removes_their_rows_and_cannot_duplicate_or_overfill() {
        for (kind, profile) in [(Kind::Human, 2), (Kind::Ai, 5)] {
            let mut app = app(kind);
            open(&mut app.world_mut().resource_mut::<Menu>(), Mode::Manage);
            app.update();
            let before = app.world().resource::<Menu>().drivers.clone();
            assert_eq!(app.world().resource::<Menu>().roster, [0]);
            assert!(
                !app.world_mut()
                    .query::<&Action>()
                    .iter(app.world())
                    .any(|a| matches!(a, Action::AddDriverProfile(0) | Action::PickDriver(0)))
            );
            click(
                &mut app,
                |a| matches!(a, Action::DriverPickerKind(Some(k)) if *k == kind),
            );
            click(
                &mut app,
                |a| matches!(a, Action::PickDriver(i) if *i == profile),
            );
            assert_eq!(app.world().resource::<Menu>().roster, [0]);
            press(&mut app, Key::Space);
            assert_eq!(app.world().resource::<Menu>().roster, [0, profile]);
            assert_ne!(selected(&app), Some(profile));
            assert!(
                !app.world_mut()
                    .query::<&Action>()
                    .iter(app.world())
                    .any(|a| matches!(a, Action::AddDriverProfile(i) | Action::PickDriver(i) if *i == profile))
            );
            assert!(
                app.world()
                    .resource::<Menu>()
                    .modals
                    .profile_editor
                    .is_none()
            );
            act(
                &mut app.world_mut().resource_mut::<Menu>(),
                Action::AddDriverProfile(profile),
            );
            assert_eq!(app.world().resource::<Menu>().roster, [0, profile]);
            if app
                .world()
                .resource::<Menu>()
                .modals
                .driver_picker
                .as_ref()
                .unwrap()
                .filter
                .is_some()
            {
                click(
                    &mut app,
                    |a| matches!(a, Action::DriverPickerKind(Some(k)) if *k == kind),
                );
            }
            click(&mut app, |a| matches!(a, Action::AddDriverProfile(4)));
            assert_eq!(app.world().resource::<Menu>().roster, [0, profile, 4]);
            for i in 1..10 {
                act(
                    &mut app.world_mut().resource_mut::<Menu>(),
                    Action::AddDriverProfile(i),
                );
            }
            app.update();
            assert_eq!(app.world().resource::<Menu>().roster.len(), 6);
            assert_eq!(app.world().resource::<Menu>().drivers, before);
            assert!(
                !app.world_mut()
                    .query::<&Action>()
                    .iter(app.world())
                    .any(|a| matches!(a, Action::AddDriverProfile(_)))
            );
            assert!(
                app.world_mut()
                    .query::<&Text>()
                    .iter(app.world())
                    .any(|t| t.0.starts_with("Race full"))
            );
            press(&mut app, Key::Escape);
            let menu = app.world().resource::<Menu>();
            assert!(matches!(
                menu.setup_actions[menu.setup_cursor].action,
                Action::OpenDriverPicker(Mode::Manage)
            ));
        }
    }

    #[test]
    fn browser_profile_editing_never_adds_drivers() {
        let fixture = test_fixture::Fixture::new();
        let mut app = app(Kind::Human);
        {
            let mut menu = app.world_mut().resource_mut::<Menu>();
            menu.driver_settings = fixture.0.join("profiles");
            for driver in &mut menu.drivers {
                driver.car = fixture.0.join("test.car");
            }
            menu.save_drivers().unwrap();
            open(&mut menu, Mode::Manage);
        }
        app.update();
        assert_eq!(selected(&app), Some(2)); // The roster player is excluded.
        let profile_id = app.world().resource::<Menu>().drivers[2].id.clone();
        click(&mut app, |a| matches!(a, Action::EditPickedProfile));
        {
            let mut menu = app.world_mut().resource_mut::<Menu>();
            menu.modals.profile_editor.as_mut().unwrap().draft.name = "Edited player".into();
        }
        click(&mut app, |a| {
            matches!(a, Action::EditProfile(EditAction::Save))
        });
        assert_eq!(selected(&app), Some(2));
        let menu = app.world().resource::<Menu>();
        assert_eq!(menu.drivers[2].id, profile_id);
        assert_eq!(menu.drivers[2].name, "Edited player");
        assert_eq!(menu.roster, [0]);
        assert_eq!(
            profiles::read_one(&menu.driver_settings.join(format!("{profile_id}.json")))
                .unwrap()
                .name,
            "Edited player"
        );

        click(&mut app, |a| matches!(a, Action::NewPickerProfile));
        app.world_mut()
            .resource_mut::<Menu>()
            .modals
            .profile_editor
            .as_mut()
            .unwrap()
            .draft
            .car = fixture.0.join("test.car");
        click(&mut app, |a| {
            matches!(a, Action::EditProfile(EditAction::Save))
        });
        let created = selected(&app).unwrap();
        assert!(created > 0);
        assert_eq!(app.world().resource::<Menu>().roster, [0]);
        click(&mut app, |a| matches!(a, Action::EditPickedProfile));
        press(&mut app, Key::Escape); // Cancel returns to the management list.
        assert_eq!(selected(&app), Some(created));
        assert!(
            app.world()
                .resource::<Menu>()
                .modals
                .profile_editor
                .is_none()
        );
        click(&mut app, |a| matches!(a, Action::EditPickedProfile));
        click(&mut app, |a| {
            matches!(a, Action::EditProfile(EditAction::Delete))
        });
        click(&mut app, |a| {
            matches!(a, Action::EditProfile(EditAction::ConfirmDelete))
        });
        assert_eq!(app.world().resource::<Menu>().roster, [0]);
        press(&mut app, Key::Escape);
        let menu = app.world().resource::<Menu>();
        assert!(matches!(
            menu.setup_actions[menu.setup_cursor].action,
            Action::OpenDriverPicker(Mode::Manage)
        ));
    }

    #[test]
    fn selector_profile_editor_returns_to_refreshed_list_and_blocks_background_input() {
        let fixture = test_fixture::Fixture::new();
        let mut app = app(Kind::Ai);
        {
            let mut menu = app.world_mut().resource_mut::<Menu>();
            menu.driver_settings = fixture.0.join("profiles");
            for driver in &mut menu.drivers {
                driver.car = fixture.0.join("test.car");
            }
            menu.save_drivers().unwrap();
        }
        click(&mut app, |a| matches!(a, Action::EditPickedProfile));
        assert_eq!(
            app.world()
                .resource::<Menu>()
                .modals
                .profile_editor
                .as_ref()
                .unwrap()
                .draft
                .name,
            "AI 1"
        );
        app.world_mut().spawn((
            Action::DismissDriverPicker,
            Interaction::Pressed,
            BackgroundColor(PAPER),
        ));
        app.world_mut().spawn((
            Action::AddDriverProfile(3),
            Interaction::Pressed,
            BackgroundColor(PAPER),
        ));
        app.update();
        assert_eq!(app.world().resource::<Menu>().roster, [0]);
        assert!(
            app.world()
                .resource::<Menu>()
                .modals
                .profile_editor
                .is_some()
        );
        click(&mut app, |a| {
            matches!(a, Action::EditProfile(EditAction::Skill(1)))
        });
        click(&mut app, |a| {
            matches!(a, Action::EditProfile(EditAction::Save))
        });
        assert!(
            app.world()
                .resource::<Menu>()
                .modals
                .profile_editor
                .is_none()
        );
        assert_eq!(selected(&app), Some(1));
        assert_eq!(app.world().resource::<Menu>().drivers[1].skill, Some(124));

        click(&mut app, |a| matches!(a, Action::NewPickerProfile));
        assert_eq!(
            app.world()
                .resource::<Menu>()
                .modals
                .profile_editor
                .as_ref()
                .unwrap()
                .draft
                .controller,
            "ai"
        );
        app.world_mut().spawn((
            Action::DismissDriverPicker,
            Interaction::Pressed,
            BackgroundColor(PAPER),
        ));
        press(&mut app, Key::Escape);
        assert_eq!(selected(&app), Some(1));
        assert!(
            app.world()
                .resource::<Menu>()
                .modals
                .profile_editor
                .is_none()
        );

        let count = app.world().resource::<Menu>().drivers.len();
        click(&mut app, |a| matches!(a, Action::NewPickerProfile));
        app.world_mut()
            .resource_mut::<Menu>()
            .modals
            .profile_editor
            .as_mut()
            .unwrap()
            .draft
            .car = fixture.0.join("test.car");
        click(&mut app, |a| {
            matches!(a, Action::EditProfile(EditAction::Save))
        });
        assert_eq!(selected(&app), Some(count));
        assert_eq!(app.world().resource::<Menu>().drivers.len(), count + 1);
        assert_eq!(app.world().resource::<Menu>().roster, [0]);
        click(&mut app, |a| matches!(a, Action::EditPickedProfile));
        click(&mut app, |a| {
            matches!(a, Action::EditProfile(EditAction::Controller))
        });
        click(&mut app, |a| {
            matches!(a, Action::EditProfile(EditAction::Save))
        });
        assert_eq!(selected(&app), Some(count)); // Follow the edited profile to its human tab.
        click(&mut app, |a| matches!(a, Action::EditPickedProfile));
        click(&mut app, |a| {
            matches!(a, Action::EditProfile(EditAction::Delete))
        });
        click(&mut app, |a| {
            matches!(a, Action::EditProfile(EditAction::ConfirmDelete))
        });
        assert_eq!(
            app.world().resource::<Menu>().drivers[selected(&app).unwrap()].controller,
            "human"
        );
        assert_eq!(app.world().resource::<Menu>().roster, [0]);
        act(
            &mut app.world_mut().resource_mut::<Menu>(),
            Action::DriverPickerKind(Some(Kind::Human)),
        );
        app.update();
        click(&mut app, |a| matches!(a, Action::NewPickerProfile));
        assert_eq!(
            app.world()
                .resource::<Menu>()
                .modals
                .profile_editor
                .as_ref()
                .unwrap()
                .draft
                .controller,
            "human"
        );
        click(&mut app, |a| {
            matches!(a, Action::EditProfile(EditAction::Cancel))
        });
        assert!(
            app.world()
                .resource::<Menu>()
                .modals
                .profile_editor
                .is_none()
        );
        assert!(
            app.world()
                .resource::<Menu>()
                .modals
                .driver_picker
                .is_some()
        );
    }

    #[test]
    fn modal_isolates_background_actions_and_closes_with_escape_x_or_outside_click() {
        let mut app = app(Kind::Ai);
        for key in [
            Key::Enter,
            Key::Character("f".into()),
            Key::Character("o".into()),
            Key::Character("+".into()),
        ] {
            press(&mut app, key);
            assert_eq!(selected(&app), Some(1));
        }
        press(&mut app, Key::Tab); // All types.
        assert_eq!(selected(&app), Some(2));
        press(&mut app, Key::Tab); // Human only.
        assert_eq!(selected(&app), Some(2));
        press(&mut app, Key::Tab); // AI only.
        assert_eq!(selected(&app), Some(1));
        app.world_mut().spawn((
            Action::RosterDriver(0),
            Interaction::Pressed,
            BackgroundColor(PAPER),
        ));
        app.world_mut()
            .spawn((Action::Back, Interaction::Pressed, BackgroundColor(PAPER)));
        app.update();
        assert_eq!(app.world().resource::<Menu>().roster, [0]);
        assert_eq!(app.world().resource::<Menu>().screen, setup::Screen::Race);
        assert!(app.world().resource::<Menu>().pending.is_none());
        assert!(!app.world().resource::<Menu>().modals.folder_dropdown);
        app.world_mut()
            .spawn((Action::Exit, Interaction::Pressed, BackgroundColor(PAPER)));
        press(&mut app, Key::Escape);
        assert!(!app.world().resource::<Menu>().quit_requested);
        assert!(
            app.world()
                .resource::<Menu>()
                .modals
                .driver_picker
                .is_none()
        );
        assert_eq!(app.world().resource::<Menu>().laps, 3);
        open(&mut app.world_mut().resource_mut::<Menu>(), Mode::Add);
        app.update();
        click(&mut app, |a| matches!(a, Action::DismissDriverPicker));
        assert!(
            app.world()
                .resource::<Menu>()
                .modals
                .driver_picker
                .is_none()
        );
        assert_eq!(app.world().resource::<Menu>().roster, [0]);
    }
}
