//! Car browsing with an explicit pack selector. The driver's car choice and
//! each car's look, shared by every driver, are the only things saved.
use super::*;
use reverserally_engine::car_performance::Row;
use reverserally_engine::settings::{CarStyleChoice, WheelOverride};

/// One choice in the picker's options view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StyleRow {
    Model,
    Textures,
    Wheels,
    Head,
}

impl StyleRow {
    pub fn name(self) -> &'static str {
        match self {
            Self::Model => "Model",
            Self::Textures => "Textures",
            Self::Wheels => "Wheels",
            Self::Head => "Head",
        }
    }
}

impl Menu {
    pub fn lobby_car_picker(&self) -> bool {
        self.lobby.as_ref().is_some_and(|s| !s.editing)
    }

    pub fn picker_cars(&self) -> &[Entry] {
        if let Some(screen) = self.lobby.as_ref().filter(|s| !s.editing) {
            screen.picker_cars()
        } else {
            &self.catalog.cars
        }
    }

    pub fn car_picker_driver(&self) -> Option<&Driver> {
        if let Some(screen) = self.lobby.as_ref().filter(|s| !s.editing) {
            screen.picker_driver()
        } else {
            self.drivers.get(self.modals.car_driver)
        }
    }

    pub fn open_cars(&mut self, profile: usize, driver: &Driver) {
        self.modals.car_driver = profile;
        self.modals.car_tier = true;
        self.car = self
            .picker_cars()
            .iter()
            .position(|c| c.path == driver.car && c.index == driver.car_index);
        self.modals.car_file = self
            .car_files()
            .iter()
            .position(|i| self.picker_cars()[*i].path == driver.car)
            .unwrap_or(0);
        self.car_page = 0;
        self.modals.car_overview_page = 0;
        self.modals.car_overview_focus = false;
        self.open_car_file(self.modals.car_file);
        self.modals.car_dropdown = true;
    }

    pub fn navigate_cars(&mut self, action: Action) {
        match action {
            Action::Cars(delta) => self.page_cars(delta),
            Action::CarFile(i) => self.open_car_file(i),
            Action::ChooseCarPack => {
                if self.lobby_car_picker() {
                    return;
                }
                if self.modals.car_tier {
                    self.modals.car_tier = false;
                    self.modals.car_overview_focus = false;
                    self.car_page = self.modals.car_file / CAR_ROWS;
                } else {
                    self.open_car_file(self.modals.car_file);
                }
            }
            Action::CarOverview(delta) => {
                self.modals.car_overview_page = page(
                    self.modals.car_overview_page,
                    delta,
                    self.file_cars().len(),
                    CAR_ROWS,
                )
            }
            Action::CloseCars | Action::DismissCars => self.modals.car_dropdown = false,
            Action::CarPanel(stats) => self.modals.car_stats = stats,
            Action::CarStyle(row) => self.cycle_car_style(row),
            _ => return,
        }
        self.dirty = true;
    }

    pub fn car_rows(&self, index: usize) -> Option<[Row; 5]> {
        let entry = self.picker_cars().get(index)?;
        if entry.error.is_some() {
            return None;
        }
        entry.stats?.rows()
    }

    /// Looks are saved with local profiles; network cars follow the viewer's options.
    pub fn car_options_available(&self) -> bool {
        !self.lobby_car_picker() && self.setup_mode != setup::Mode::Multiplayer
    }

    pub fn car_style_defaults(&self) -> CarStyleChoice {
        self.preferences
            .as_ref()
            .map_or((false, WheelOverride::Off, true, true), |a| {
                (
                    a.hd_cars,
                    a.default_wheel_style,
                    !a.default_sd_head,
                    a.hd_car_textures,
                )
            })
    }

    fn style_target(&self) -> Option<&Entry> {
        if !self.car_options_available() {
            return None;
        }
        self.car.and_then(|i| self.picker_cars().get(i))
    }

    /// The highlighted car's choices, with their shown values.
    pub fn car_style_rows(&self) -> Vec<(StyleRow, String)> {
        let Some(car) = self.style_target() else {
            return Vec::new();
        };
        let style = self.car_setups.style(&car.path, car.index);
        let defaults = self.car_style_defaults();
        let quality = |hd| if hd { "HD" } else { "SD" };
        let wheels = |choice| match choice {
            WheelOverride::Off if car.hd_wheels => "Car's own",
            WheelOverride::Off | WheelOverride::Sphere => "Sphere",
            WheelOverride::Cylinder => "Cylinder",
        };
        let shown = |choice: Option<&str>, default: &str| {
            choice.map_or_else(|| format!("Default ({default})"), str::to_owned)
        };
        let hd = style.resolve(defaults).0;
        let mut rows = Vec::new();
        if car.hd {
            rows.push((
                StyleRow::Model,
                shown(style.hd_model.map(quality), quality(defaults.0)),
            ));
        }
        let on_off = |on| if on { "On" } else { "Off" };
        if car.hd_texture && hd {
            rows.push((
                StyleRow::Textures,
                shown(style.textures.map(on_off), on_off(defaults.3)),
            ));
        }
        rows.push((
            StyleRow::Wheels,
            shown(style.wheels.map(wheels), wheels(defaults.1)),
        ));
        if car.hd_head && hd {
            rows.push((
                StyleRow::Head,
                shown(style.hd_head.map(quality), quality(defaults.2)),
            ));
        }
        rows
    }

    /// Steps one choice and saves it for the car, whoever drives it.
    pub fn cycle_car_style(&mut self, row: StyleRow) {
        if !self.car_style_rows().iter().any(|(shown, _)| *shown == row) {
            return;
        }
        let Some(car) = self.style_target() else {
            return;
        };
        let (path, index, own_wheels) = (car.path.clone(), car.index, car.hd_wheels);
        let mut style = self.car_setups.style(&path, index);
        let toggle = |choice: Option<bool>| match choice {
            None => Some(false),
            Some(false) => Some(true),
            Some(true) => None,
        };
        match row {
            StyleRow::Model => style.hd_model = toggle(style.hd_model),
            StyleRow::Head => style.hd_head = toggle(style.hd_head),
            StyleRow::Textures => style.textures = toggle(style.textures),
            StyleRow::Wheels => {
                style.wheels = match style.wheels {
                    None if own_wheels => Some(WheelOverride::Off),
                    None | Some(WheelOverride::Off) => Some(WheelOverride::Sphere),
                    Some(WheelOverride::Sphere) => Some(WheelOverride::Cylinder),
                    Some(WheelOverride::Cylinder) => None,
                }
            }
        }
        let previous = self.car_setups.clone();
        self.car_setups.set(&path, index, style);
        self.mark_style_edit(previous);
        self.dirty = true;
    }

    /// Group by the complete source path, including packs with identical filenames.
    pub fn car_files(&self) -> Vec<usize> {
        let mut paths = std::collections::HashSet::new();
        self.picker_cars()
            .iter()
            .enumerate()
            .filter_map(|(i, car)| paths.insert(&car.path).then_some(i))
            .collect()
    }

    pub fn file_cars(&self) -> Vec<usize> {
        let files = self.car_files();
        let Some(file) = files
            .get(self.modals.car_file)
            .map(|i| &self.picker_cars()[*i].path)
        else {
            return Vec::new();
        };
        self.picker_cars()
            .iter()
            .enumerate()
            .filter_map(|(i, car)| (&car.path == file).then_some(i))
            .collect()
    }

    pub fn open_car_file(&mut self, file: usize) {
        if file >= self.car_files().len() {
            return;
        }
        if self.modals.car_file != file {
            self.modals.car_overview_page = 0;
        }
        self.modals.car_file = file;
        self.modals.car_overview_focus = false;
        let cars = self.file_cars();
        let selected = self
            .car
            .filter(|i| cars.contains(i))
            .or_else(|| cars.first().copied());
        self.car = selected;
        self.car_page = cars.iter().position(|i| Some(*i) == selected).unwrap_or(0) / CAR_ROWS;
        self.modals.car_tier = true;
    }

    pub fn move_car_cursor(&mut self, delta: i32) {
        self.modals.car_overview_focus = false;
        if self.modals.car_tier {
            let cars = self.file_cars();
            if cars.is_empty() {
                return;
            }
            let current = cars.iter().position(|i| Some(*i) == self.car).unwrap_or(0);
            let next = page(current, delta, cars.len(), 1);
            self.car = Some(cars[next]);
            self.car_page = next / CAR_ROWS;
        } else {
            let files = self.car_files();
            if files.is_empty() {
                return;
            }
            self.modals.car_file = page(self.modals.car_file, delta, files.len(), 1);
            self.car_page = self.modals.car_file / CAR_ROWS;
            self.modals.car_overview_page = 0;
        }
    }

    pub fn page_cars(&mut self, delta: i32) {
        self.modals.car_overview_focus = false;
        let entries = if self.modals.car_tier {
            self.file_cars()
        } else {
            self.car_files()
        };
        self.car_page = page(self.car_page, delta, entries.len(), CAR_ROWS);
        if self.modals.car_tier {
            self.car = entries.get(self.car_page * CAR_ROWS).copied();
        } else {
            self.modals.car_file = self.car_page * CAR_ROWS;
            self.modals.car_overview_page = 0;
        }
    }

    pub fn car_file_label(&self, i: usize) -> String {
        let path = &self.picker_cars()[i].path;
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let packs: Vec<_> = self
            .car_files()
            .into_iter()
            .map(|other| &self.picker_cars()[other].path)
            .filter(|other| other.file_stem() == path.file_stem())
            .collect();
        if packs.len() > 1 {
            let parent = path.parent().unwrap_or_else(|| std::path::Path::new(""));
            let common = parent
                .ancestors()
                .find(|root| packs.iter().all(|pack| pack.starts_with(root)));
            let directory = common
                .and_then(|root| parent.strip_prefix(root).ok())
                .unwrap_or(parent);
            let directory = if directory.as_os_str().is_empty() {
                std::path::Path::new(".")
            } else {
                directory
            };
            format!("{name} [{}]", directory.display())
        } else {
            name.into_owned()
        }
    }
}

const STAT_NAMES: [&str; 5] = [
    "Top speed",
    "100 m sprint",
    "Tarmac cornering",
    "Offroad cornering",
    "Weight",
];
const BAR_WIDTH: f32 = 106.;

pub fn handles(action: Action) -> bool {
    matches!(
        action,
        Action::Car(_)
            | Action::Cars(_)
            | Action::CarFile(_)
            | Action::ChooseCarPack
            | Action::CarOverview(_)
            | Action::CarPanel(_)
            | Action::CarStyle(_)
            | Action::CloseCars
            | Action::DismissCars
            | Action::OpenEditor(super::editing::Target::Car)
            // Touch matches the roster from the open picker.
            | Action::MatchRosterCars
            | Action::MatchRosterPack
    )
}

pub fn keyboard_action(menu: &mut Menu, keys: &ButtonInput<Key>, shift: bool) -> Option<Action> {
    if keys.just_pressed(Key::Escape) {
        Some(Action::CloseCars)
    } else if reverserally_core::input::menu_select(keys) {
        if menu.modals.car_tier {
            menu.car.map(Action::Car)
        } else {
            Some(Action::CarFile(menu.modals.car_file))
        }
    } else if keys.just_pressed(Key::Tab) && !menu.modals.car_tier {
        menu.modals.car_overview_focus = !menu.modals.car_overview_focus;
        menu.dirty = true;
        None
    } else if keys.just_pressed(Key::Tab) && menu.car_options_available() {
        Some(Action::CarPanel(!menu.modals.car_stats))
    } else if let Some(row) = ["1", "2", "3", "4"]
        .iter()
        .position(|digit| keys.just_pressed(Key::Character((*digit).into())))
        .filter(|_| menu.modals.car_tier && !menu.modals.car_stats)
    {
        menu.car_style_rows()
            .get(row)
            .map(|(row, _)| Action::CarStyle(*row))
    } else if keys.just_pressed(Key::ArrowUp) || keys.just_pressed(Key::ArrowDown) {
        let delta = if keys.just_pressed(Key::ArrowUp) {
            -1
        } else {
            1
        };
        menu.move_car_cursor(delta);
        menu.dirty = true;
        None
    } else if keys.just_pressed(Key::ArrowLeft) && menu.modals.car_tier {
        Some(Action::ChooseCarPack)
    } else if keys.just_pressed(Key::ArrowRight) && !menu.modals.car_tier {
        Some(Action::CarFile(menu.modals.car_file))
    } else if let Some(delta) = reverserally_core::input::menu_page_delta(keys) {
        Some(
            if !menu.modals.car_tier && (menu.modals.car_overview_focus || shift) {
                Action::CarOverview(delta)
            } else {
                Action::Cars(delta)
            },
        )
    } else {
        None
    }
}

pub fn dropdown(commands: &mut Commands, root: Entity, menu: &Menu) {
    let lobby = menu.lobby_car_picker();
    let z = 20;
    let overlay = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            GlobalZIndex(z),
            ChildOf(root),
        ))
        .id();
    commands.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        Button,
        Action::DismissCars,
        BackgroundColor(Color::NONE),
        ChildOf(overlay),
    ));
    let row = menu
        .roster
        .iter()
        .position(|i| *i == menu.modals.car_driver)
        .unwrap_or(0);
    let panel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(282.),
                top: px(if lobby {
                    210.
                } else {
                    (132. + (row % ROSTER_ROWS) as f32 * 20.).min(340.)
                }),
                width: px(630.),
                height: px(378.),
                border: UiRect::all(px(2)),
                ..default()
            },
            GlobalZIndex(z + 1),
            FocusBox,
            Interaction::default(),
            bevy::ui::FocusPolicy::Block,
            BorderColor::all(BLUE),
            BackgroundColor(PAPER),
            ChildOf(overlay),
        ))
        .id();
    let files = menu.car_files();
    let cars = menu.file_cars();
    label(
        commands,
        panel,
        format!(
            "{} - Choose car",
            menu.car_picker_driver()
                .map_or("Driver", |d| d.name.as_str())
        ),
        10.,
        8.,
        17.,
        BLUE,
    );
    label(commands, panel, "Car pack", 10., 42., 16., BLUE);
    let pack = files.get(menu.modals.car_file).map_or_else(
        || "No packs available".to_owned(),
        |i| menu.car_file_label(*i),
    );
    button(
        commands,
        panel,
        pack,
        [95., 34., 522., 30.],
        (!lobby && !files.is_empty()).then_some(Action::ChooseCarPack),
        !menu.modals.car_tier,
        true,
    );
    let panel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(36.),
                width: percent(100),
                height: px(342.),
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    let entries = if menu.modals.car_tier { &cars } else { &files };
    for (row, i) in entries
        .iter()
        .skip(menu.car_page * CAR_ROWS)
        .take(CAR_ROWS)
        .enumerate()
    {
        let car = &menu.picker_cars()[*i];
        let (text, action, focused) = if menu.modals.car_tier {
            (
                format!(
                    "{}{}{}",
                    car.name,
                    if car.hd { " [HD]" } else { "" },
                    if car.error.is_some() { " *" } else { "" }
                ),
                Action::Car(*i),
                menu.car == Some(*i),
            )
        } else {
            let file = menu.car_page * CAR_ROWS + row;
            (
                format!("{}  >", menu.car_file_label(*i)),
                Action::CarFile(file),
                menu.modals.car_file == file,
            )
        };
        button(
            commands,
            panel,
            text,
            [3., 36. + row as f32 * 31., 289., 30.],
            Some(action),
            focused,
            false,
        );
    }
    if entries.is_empty() {
        label(commands, panel, "No cars available", 10., 50., 16., INK);
    }
    button(
        commands,
        panel,
        "<",
        [8., 263., 36., 30.],
        Some(Action::Cars(-1)),
        false,
        true,
    );
    label(
        commands,
        panel,
        format!(
            "{} / {}",
            menu.car_page + 1,
            entries.len().div_ceil(CAR_ROWS).max(1)
        ),
        62.,
        270.,
        16.,
        BLUE,
    );
    button(
        commands,
        panel,
        ">",
        [155., 263., 36., 30.],
        Some(Action::Cars(1)),
        false,
        true,
    );
    button(
        commands,
        panel,
        "Close",
        [200., 263., 86., 30.],
        Some(Action::CloseCars),
        false,
        false,
    );
    if menu.modals.car_tier {
        if let Some(car) = menu.car.and_then(|i| menu.picker_cars().get(i)) {
            label(
                commands,
                panel,
                car.name.chars().take(24).collect::<String>(),
                307.,
                36.,
                16.,
                BLUE,
            );
            let edit = Action::OpenEditor(super::editing::Target::Car);
            if !lobby && super::capabilities::allows(menu.android_app(), edit) {
                button(
                    commands,
                    panel,
                    "Edit",
                    [552., 33., 65., 24.],
                    Some(edit),
                    false,
                    true,
                );
            }
        }
        if let Some(image) = &menu.modals.car_preview_image {
            notice(
                commands,
                panel,
                &menu.modals.car_preview_notice,
                [307., 54., 300., 42.],
            );
            thumbnail(commands, panel, image, [420., 97., 90., 90.]);
        } else {
            notice(
                commands,
                panel,
                &menu.modals.car_preview_notice,
                [307., 72., 300., 112.],
            );
        }
        let options = menu.car_options_available();
        if options && !menu.modals.car_stats {
            for (row, (choice, value)) in menu.car_style_rows().into_iter().enumerate() {
                let y = 191. + row as f32 * 28.;
                label(commands, panel, choice.name(), 307., y + 4., 13., BLUE);
                button(
                    commands,
                    panel,
                    value,
                    [385., y, 232., 24.],
                    Some(Action::CarStyle(choice)),
                    false,
                    true,
                );
            }
        } else {
            let rows = menu.car.and_then(|i| menu.car_rows(i));
            for row in 0..5 {
                let shown = rows.as_ref().map(|rows| &rows[row]);
                let y = 191. + row as f32 * 20.;
                label(commands, panel, STAT_NAMES[row], 307., y, 13., BLUE);
                if let Some(level) = shown.map_or(Some(0.), |row| row.level) {
                    for (width, color) in [(BAR_WIDTH, MUTED), (BAR_WIDTH * level, BLUE)] {
                        commands.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: px(445.),
                                top: px(y + 4.),
                                width: px(width),
                                height: px(10.),
                                ..default()
                            },
                            BackgroundColor(color),
                            ChildOf(panel),
                        ));
                    }
                }
                label(
                    commands,
                    panel,
                    shown.map_or("--", |row| row.value.as_str()),
                    557.,
                    y,
                    13.,
                    BLUE,
                );
            }
            if rows.is_none() {
                notice(
                    commands,
                    panel,
                    "Stats unavailable",
                    [307., 289., 310., 15.],
                );
            }
        }
        if options {
            for (x, text, stats) in [(307., "Options", false), (465., "Stats", true)] {
                button(
                    commands,
                    panel,
                    text,
                    [x, 308., 152., 28.],
                    Some(Action::CarPanel(stats)),
                    menu.modals.car_stats == stats,
                    true,
                );
            }
        }
    } else {
        for (row, i) in cars
            .iter()
            .skip(menu.modals.car_overview_page * CAR_ROWS)
            .take(CAR_ROWS)
            .enumerate()
        {
            let car = &menu.picker_cars()[*i];
            let y = 36. + row as f32 * 31.;
            if let Some(image) = menu
                .modals
                .car_file_images
                .iter()
                .find(|(index, _)| *index == car.index)
                .and_then(|(_, image)| image.as_ref())
            {
                thumbnail(commands, panel, image, [312., y, 32., 30.]);
            }
            // Use the same clipped single-line name control as the picker rows.
            button_colored(
                commands,
                panel,
                format!(
                    "{}{}{}",
                    car.name,
                    if car.hd { " [HD]" } else { "" },
                    if car.error.is_some() { " *" } else { "" }
                ),
                [354., y, 263., 30.],
                None,
                ButtonStyle {
                    selected: false,
                    outlined: false,
                    color: INK,
                },
            );
        }
        if cars.len() > CAR_ROWS {
            button(
                commands,
                panel,
                "<",
                [307., 263., 36., 30.],
                Some(Action::CarOverview(-1)),
                false,
                true,
            );
            label(
                commands,
                panel,
                format!(
                    "{} / {}",
                    menu.modals.car_overview_page + 1,
                    cars.len().div_ceil(CAR_ROWS)
                ),
                361.,
                270.,
                14.,
                BLUE,
            );
            button(
                commands,
                panel,
                ">",
                [453., 263., 36., 30.],
                Some(Action::CarOverview(1)),
                false,
                true,
            );
        }
        notice(
            commands,
            panel,
            &menu.modals.car_file_notice,
            [307., 295., 307., 15.],
        );
    }
}

pub fn thumbnail(
    commands: &mut Commands,
    parent: Entity,
    image: &Handle<Image>,
    [x, y, w, h]: [f32; 4],
) {
    commands.spawn((
        ImageNode::new(image.clone()),
        Node {
            position_type: PositionType::Absolute,
            left: px(x),
            top: px(y),
            width: px(w),
            height: px(h),
            ..default()
        },
        ChildOf(parent),
    ));
}

pub fn notice(commands: &mut Commands, parent: Entity, text: &str, [x, y, w, h]: [f32; 4]) {
    commands.spawn((
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(12.),
            ..default()
        },
        TextColor(INK),
        Node {
            position_type: PositionType::Absolute,
            left: px(x),
            top: px(y),
            width: px(w),
            height: px(h),
            overflow: Overflow::clip(),
            ..default()
        },
        ChildOf(parent),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn styled_cars() -> Vec<Entry> {
        [
            (false, false, false),
            (true, false, false),
            (true, true, true),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (hd, hd_wheels, hd_head))| Entry {
            lap_length: 0,
            hd_texture: hd_head,
            gr2: false,
            ai_route: true,
            pit_crews: true,
            path: PathBuf::from("cars.car"),
            name: format!("Car {i}"),
            group: "Cars".into(),
            index: i as u32,
            error: None,
            stats: None,
            grid_slots: 6,
            hd,
            hd_wheels,
            hd_head,
        })
        .collect()
    }

    #[test]
    fn car_options_follow_the_car_and_are_kept_per_car_for_every_driver() {
        use reverserally_engine::{car_setups::CarSetups, settings::CarStyle};
        let directory = std::env::temp_dir().join(format!("rr-car-options-{}", stamp()));
        let mut menu = Menu {
            preferences: Some(<Args as clap::Parser>::parse_from([
                "game",
                "--hd-cars",
                "true",
            ])),
            drivers: default_drivers(None),
            roster: vec![0, 1],
            driver_settings: directory.join("settings/profiles"),
            ..default()
        };
        menu.catalog.cars = styled_cars();
        for driver in &mut menu.drivers {
            driver.car = "cars.car".into();
        }
        menu.save_drivers().unwrap();
        let file = launch::car_setups_file(&menu.driver_settings);
        assert_eq!(file, directory.join("settings/car-setups.json"));
        let profiles = |menu: &Menu| {
            ["default-01", "default-02"]
                .map(|id| fs::read(menu.driver_settings.join(format!("{id}.json"))).unwrap())
        };
        let untouched = profiles(&menu);
        let drivers = menu.drivers.clone();
        menu.open_cars(0, &drivers[0]);
        let car = std::path::Path::new("cars.car");
        let rows = |menu: &Menu| {
            menu.car_style_rows()
                .into_iter()
                .map(|(row, value)| (row, value.leak() as &str))
                .collect::<Vec<_>>()
        };
        // An SD car only chooses wheels; its own wheels are the spheres.
        assert_eq!(rows(&menu), [(StyleRow::Wheels, "Default (Sphere)")]);
        menu.navigate_cars(Action::CarStyle(StyleRow::Model));
        assert!(!file.exists());
        for expected in ["Sphere", "Cylinder", "Default (Sphere)"] {
            menu.navigate_cars(Action::CarStyle(StyleRow::Wheels));
            assert_eq!(rows(&menu), [(StyleRow::Wheels, expected)]);
        }
        // Returning to the defaults forgets the car.
        assert_eq!(CarSetups::load(&file).unwrap(), CarSetups::default());
        // An HD model without parts of its own adds only the model choice.
        menu.car = Some(1);
        assert_eq!(
            rows(&menu),
            [
                (StyleRow::Model, "Default (HD)"),
                (StyleRow::Wheels, "Default (Sphere)")
            ]
        );
        menu.car = Some(2);
        assert_eq!(
            rows(&menu),
            [
                (StyleRow::Model, "Default (HD)"),
                (StyleRow::Textures, "Default (On)"),
                (StyleRow::Wheels, "Default (Car's own)"),
                (StyleRow::Head, "Default (HD)"),
            ]
        );
        // Textures step Off, On and back to the default, which forgets the car.
        for (expected, saved) in [("Off", Some(false)), ("On", Some(true))] {
            menu.navigate_cars(Action::CarStyle(StyleRow::Textures));
            assert_eq!(rows(&menu)[1], (StyleRow::Textures, expected));
            menu.wait_for_save();
            assert_eq!(
                CarSetups::load(&file).unwrap().style(car, 2).textures,
                saved
            );
        }
        menu.navigate_cars(Action::CarStyle(StyleRow::Textures));
        assert_eq!(rows(&menu)[1], (StyleRow::Textures, "Default (On)"));
        menu.wait_for_save();
        assert_eq!(CarSetups::load(&file).unwrap(), CarSetups::default());
        menu.navigate_cars(Action::CarStyle(StyleRow::Textures));
        menu.navigate_cars(Action::CarStyle(StyleRow::Wheels));
        menu.navigate_cars(Action::CarStyle(StyleRow::Head));
        assert_eq!(
            rows(&menu)[1..],
            [
                (StyleRow::Textures, "Off"),
                (StyleRow::Wheels, "Car's own"),
                (StyleRow::Head, "SD")
            ]
        );
        // The SD model has no HD head or texture to choose; the saved choices remain.
        menu.navigate_cars(Action::CarStyle(StyleRow::Model));
        assert_eq!(
            rows(&menu),
            [(StyleRow::Model, "SD"), (StyleRow::Wheels, "Car's own")]
        );
        let style = CarStyle {
            hd_model: Some(false),
            wheels: Some(WheelOverride::Off),
            hd_head: Some(false),
            textures: Some(false),
        };
        assert_eq!(menu.car_setups.style(car, 2), style);
        menu.wait_for_save();
        assert_eq!(CarSetups::load(&file).unwrap(), menu.car_setups);
        // The look belongs to the car: another driver's picker shows the same
        // choices, no profile changes and browsing assigns nothing.
        menu.navigate_cars(Action::CloseCars);
        menu.open_cars(1, &drivers[1]);
        menu.car = Some(2);
        assert_eq!(
            rows(&menu),
            [(StyleRow::Model, "SD"), (StyleRow::Wheels, "Car's own")]
        );
        assert_eq!(menu.drivers, drivers);
        assert_eq!(profiles(&menu), untouched);
        // Every driver of that car launches with its look; other cars do not.
        menu.drivers[1].car_index = 2;
        let mut third = menu.drivers[1].clone();
        third.car_index = 1;
        let mut entries = driver_roster([&menu.drivers[0], &menu.drivers[1], &third]);
        menu.drivers[0].car_index = 2;
        entries.extend(driver_roster([&menu.drivers[0]]));
        launch::style_roster(&mut entries, &menu.car_setups);
        let expected =
            serde_json::json!({"hd_model":false,"wheels":"off","hd_head":false,"textures":false});
        assert_eq!(
            entries
                .iter()
                .map(|entry| entry.get("car_style").cloned())
                .collect::<Vec<_>>(),
            [None, Some(expected.clone()), None, Some(expected)]
        );
        // The graphics options are only the defaults, here with HD turned off.
        let mut args = <Args as clap::Parser>::parse_from(["reverserally"]);
        args.hd_cars = false;
        args.default_wheel_style = WheelOverride::Cylinder;
        args.hd_car_textures = false;
        menu.preferences = Some(args);
        menu.car = Some(1);
        assert_eq!(
            rows(&menu),
            [
                (StyleRow::Model, "Default (SD)"),
                (StyleRow::Wheels, "Default (Cylinder)")
            ]
        );
        assert_eq!(
            menu.car_style_defaults(),
            (false, WheelOverride::Cylinder, true, false)
        );
        // The car's own HD choice still shows its textures, defaulting to Off.
        menu.car = Some(2);
        assert_eq!(
            rows(&menu)[..2],
            [(StyleRow::Model, "SD"), (StyleRow::Wheels, "Car's own")]
        );
        menu.navigate_cars(Action::CarStyle(StyleRow::Model));
        assert_eq!(rows(&menu)[1], (StyleRow::Textures, "Off"));
        menu.navigate_cars(Action::CarStyle(StyleRow::Textures));
        menu.navigate_cars(Action::CarStyle(StyleRow::Textures));
        assert_eq!(rows(&menu)[1], (StyleRow::Textures, "Default (Off)"));
        menu.navigate_cars(Action::CarStyle(StyleRow::Textures));
        menu.navigate_cars(Action::CarStyle(StyleRow::Model));
        menu.navigate_cars(Action::CarStyle(StyleRow::Model));
        assert_eq!(menu.car_setups.style(car, 2), style);
        // Keyboard: Tab swaps the views and digits step the shown options.
        menu.car = Some(2);
        menu.preferences = None;
        let press = |menu: &mut Menu, key: Key| {
            let mut keys = ButtonInput::default();
            keys.press(key);
            if let Some(action) = keyboard_action(menu, &keys, false) {
                menu.navigate_cars(action);
            }
        };
        press(&mut menu, Key::Character("1".into()));
        assert_eq!(rows(&menu)[0], (StyleRow::Model, "HD"));
        press(&mut menu, Key::Tab);
        assert!(menu.modals.car_stats);
        press(&mut menu, Key::Character("1".into()));
        assert_eq!(rows(&menu)[0], (StyleRow::Model, "HD"));
        press(&mut menu, Key::Tab);
        assert!(!menu.modals.car_stats);
        assert!(menu.modals.car_dropdown);
        // Network cars follow the viewer's options, so their pickers offer none.
        menu.setup_mode = setup::Mode::Multiplayer;
        assert!(rows(&menu).is_empty());
        menu.navigate_cars(Action::CarStyle(StyleRow::Model));
        menu.wait_for_save();
        assert_eq!(
            CarSetups::load(&file).unwrap().style(car, 2).hd_model,
            Some(true)
        );
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn car_picker_keyboard_and_mouse_preserve_selection_until_confirmed() {
        let directory = std::env::temp_dir().join(format!("rr-car-tiers-{}", stamp()));
        let mut menu = Menu {
            drivers: default_drivers(None),
            roster: vec![0],
            driver_settings: directory.join("profiles"),
            ..default()
        };
        menu.catalog.cars = (0..18)
            .map(|i| Entry {
                lap_length: 0,
                path: PathBuf::from(format!("file-{}.car", i / 2)),
                index: (i % 2) as u32,
                name: format!("Car {i}"),
                group: String::new(),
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
            })
            .collect();
        for driver in &mut menu.drivers {
            driver.car = "file-0.car".into();
        }
        menu.save_drivers().unwrap();
        let saved = fs::read(menu.driver_settings.join("default-01.json")).unwrap();
        let mut app = App::new();
        app.insert_resource(menu)
            .init_resource::<ButtonInput<Key>>()
            .init_resource::<reverserally_core::preview::State>()
            .add_message::<AppExit>()
            .add_systems(
                Update,
                (poll_menu_saves, keyboard, hover_car, buttons).chain(),
            );
        let window = app
            .world_mut()
            .spawn(Window {
                focused: true,
                ..default()
            })
            .id();
        let open = app
            .world_mut()
            .spawn((
                Action::OpenCars(0),
                Interaction::Pressed,
                BackgroundColor(PAPER),
            ))
            .id();
        app.update();
        app.world_mut().despawn(open);
        fn press(app: &mut App, key: Key) {
            app.world_mut()
                .resource_mut::<ButtonInput<Key>>()
                .press(key);
            app.update();
        }
        assert!(app.world().resource::<Menu>().modals.car_tier);
        assert_eq!(app.world().resource::<Menu>().car, Some(0));
        press(&mut app, Key::ArrowLeft);
        assert!(!app.world().resource::<Menu>().modals.car_tier);
        press(&mut app, Key::ArrowUp);
        assert_eq!(app.world().resource::<Menu>().modals.car_file, 8);
        assert_eq!(app.world().resource::<Menu>().car_page, 1);
        press(&mut app, Key::ArrowRight);
        assert!(app.world().resource::<Menu>().modals.car_tier);
        assert_eq!(app.world().resource::<Menu>().car, Some(16));
        press(&mut app, Key::ArrowDown);
        assert_eq!(app.world().resource::<Menu>().car, Some(17));
        press(&mut app, Key::ArrowRight);
        assert_eq!(app.world().resource::<Menu>().car, Some(17));
        press(&mut app, Key::ArrowLeft);
        assert_eq!(app.world().resource::<Menu>().modals.car_file, 8);
        press(&mut app, Key::ArrowRight);
        assert_eq!(app.world().resource::<Menu>().car, Some(17));
        press(&mut app, Key::ArrowLeft);
        let hover = app
            .world_mut()
            .spawn((
                Action::CarFile(0),
                Interaction::Hovered,
                BackgroundColor(PAPER),
            ))
            .id();
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(Vec2::new(10., 10.)));
        app.update();
        assert_eq!(app.world().resource::<Menu>().modals.car_file, 0);
        press(&mut app, Key::ArrowDown);
        app.update();
        assert_eq!(app.world().resource::<Menu>().modals.car_file, 1);
        app.world_mut().despawn(hover);
        assert_eq!(
            fs::read(directory.join("profiles/default-01.json")).unwrap(),
            saved
        );
        // Space in the file tier opens that pack, and only the second Space saves.
        press(&mut app, Key::Enter);
        assert!(!app.world().resource::<Menu>().modals.car_tier);
        assert!(app.world().resource::<Menu>().pending.is_none());
        press(&mut app, Key::Space);
        assert_eq!(
            fs::read(directory.join("profiles/default-01.json")).unwrap(),
            saved
        );
        press(&mut app, Key::ArrowDown);
        press(&mut app, Key::Space);
        app.world_mut().resource_mut::<Menu>().wait_for_save();
        app.update();
        let menu = app.world().resource::<Menu>();
        assert!(!menu.modals.car_dropdown);
        assert_eq!(menu.drivers[0].car, PathBuf::from("file-1.car"));
        assert_eq!(menu.drivers[0].car_index, 1);
        assert_eq!(menu.drivers[1].car, PathBuf::from("file-0.car"));
        // A pressed row left over from the closing frame cannot save again.
        app.world_mut()
            .spawn((Action::Car(2), Interaction::Pressed, BackgroundColor(PAPER)));
        app.update();
        assert_eq!(app.world().resource::<Menu>().drivers[0].car_index, 1);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn car_picker_groups_paths_and_navigates_each_tier_without_saving() {
        let mut menu = Menu {
            car: Some(8),
            ..default()
        };
        // The catalog need not keep a pack's cars contiguous. Identical file
        // names in different directories still represent separate files.
        menu.catalog.cars = (0..20)
            .map(|i| Entry {
                lap_length: 0,
                path: PathBuf::from(format!("{}/Cars.car", i % 2)),
                index: (i / 2) as u32,
                name: format!("Car {i}"),
                group: "Cars".into(),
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
            })
            .collect();
        assert_eq!(menu.car_files(), vec![0, 1]);
        assert_eq!(menu.car_file_label(0), "Cars [0]");
        menu.open_car_file(0);
        assert_eq!(menu.car, Some(8));
        menu.move_car_cursor(-1);
        assert_eq!(menu.car, Some(6));
        menu.move_car_cursor(-1);
        assert_eq!(menu.car, Some(4));
        menu.page_cars(1);
        assert_eq!(menu.car, Some(14));
        menu.move_car_cursor(1);
        assert_eq!(menu.car, Some(16));
        menu.modals.car_tier = false;
        menu.move_car_cursor(1);
        assert_eq!(menu.modals.car_file, 1);
        assert_eq!(menu.car, Some(16));
        menu.open_car_file(1);
        assert_eq!(menu.car, Some(1));
        menu.move_car_cursor(-1);
        assert_eq!(menu.car, Some(19));
        assert_eq!(menu.car_page, 1);
        menu.catalog.cars.clear();
        menu.move_car_cursor(1);
        menu.open_car_file(0);
        assert!(menu.file_cars().is_empty());
    }
}
