//! Explicit mobile screens share menu actions and keep drafts out of simulation state.
use super::*;
use bevy::ecs::system::SystemParam;
use reverserally_core::preview::TimeText as _;
use reverserally_core::touch_ui::{self as skin, Tone, Ui};

pub fn configure(app: &mut App, android: bool) {
    if !android {
        return;
    }
    #[cfg(target_os = "android")]
    app.add_systems(Update, text_input.after(buttons));
    app.init_resource::<ScrollMemory>()
        .add_systems(Update, resized.before(paint))
        .add_systems(
            Update,
            navigate.after(gestures).before(buttons).run_if(menu_active),
        )
        .add_systems(
            Update,
            gestures
                .in_set(reverserally_core::race_flow::TouchScrollSet)
                .before(reverserally_core::quit::Input)
                .before(crate::options::Input)
                .before(buttons),
        )
        .add_systems(PostUpdate, (restore_scroll, skin::paint_buttons).chain());
}

#[derive(Component)]
enum Navigation {
    Section(setup::ComponentFocus),
    TrackInfo(usize),
    /// Opens a racing AI driver's rating steppers, or closes them.
    Ratings(usize),
}

fn navigate(
    mut menu: ResMut<Menu>,
    mut preview: ResMut<reverserally_core::preview::State>,
    window: Single<&Window>,
    interactions: Query<(&Interaction, &Navigation), Changed<Interaction>>,
) {
    if !menu.android_app()
        || !window.focused
        || menu.assets_busy()
        || !menu.modals.notices.is_empty()
        || menu.modals.options_open
        || preview.info.is_some()
    {
        return;
    }
    for (interaction, navigation) in &interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *navigation {
            Navigation::Section(section) => {
                menu.setup_component = section;
                menu.setup_cursor = 0;
                menu.dirty = true;
            }
            Navigation::Ratings(i) => {
                menu.touch_ratings = (menu.touch_ratings != Some(i)).then_some(i);
                menu.dirty = true;
            }
            Navigation::TrackInfo(i) => {
                let track = &menu.catalog.tracks[i];
                preview.pace = menu.pace();
                preview.show(
                    track.path.clone(),
                    track.name.clone(),
                    track.error.clone(),
                    menu.preferences
                        .as_ref()
                        .is_some_and(|a| a.preferences.game.reverse_track),
                );
            }
        }
    }
}
pub fn usable_rect(window: &Window) -> Rect {
    #[cfg(feature = "android-spike")]
    {
        reverserally_core::android::usable_rect(window)
    }
    #[cfg(not(feature = "android-spike"))]
    {
        Rect::from_corners(Vec2::ZERO, window.size())
    }
}
fn resized(
    window: Single<&Window>,
    scale: Option<Res<UiScale>>,
    mut menu: Option<ResMut<Menu>>,
    mut last: Local<Option<(Rect, u32)>>,
) {
    let next = (usable_rect(&window), scale.map_or(1., |s| s.0).to_bits());
    if *last != Some(next) {
        *last = Some(next);
        if let Some(menu) = menu.as_mut().filter(|m| m.android_app()) {
            menu.dirty = true;
        }
    }
}
pub use reverserally_core::touch_ui::{ScrollKey, scroll};

pub fn draw(
    commands: &mut Commands,
    root: Entity,
    menu: &mut Menu,
    preview: &reverserally_core::preview::State,
    window: &Window,
    scale: f32,
) {
    if menu.modals.options_open && menu.modals.notices.is_empty() {
        return;
    }
    commands.entity(root).insert((
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(skin::BACKGROUND),
    ));
    let area = usable_rect(window);
    let canvas = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(area.min.x / scale),
                top: px(area.min.y / scale),
                width: px(area.width() / scale),
                height: px(area.height() / scale),
                ..default()
            },
            GlobalZIndex(40),
            ChildOf(root),
        ))
        .id();
    let mut ui = Ui::new(commands, scale);
    if let Some(notice) = menu.modals.notices.front() {
        let (body, footer) = ui.screen(canvas, &notice.title, "", None::<Action>);
        scroll(ui.commands, body, "notice");
        let card = ui.card(body);
        ui.text(card, &notice.message, 19., skin::TEXT);
        if notice.calibration {
            for (i, (text, action)) in modals::CALIBRATION_CHOICES.into_iter().enumerate() {
                let tone = if i == 0 { Tone::Primary } else { Tone::Quiet };
                ui.button(footer, text, Some(action), tone);
            }
        } else if notice.pending {
            ui.note(footer, "Please wait...");
        } else {
            ui.button(footer, "Continue", Some(Action::CloseNotice), Tone::Primary);
        }
    } else if menu.modals.profile_editor.is_some() {
        profile_editor::touch::draw(&mut ui, canvas, menu);
    } else if menu.modals.driver_stats.is_some() {
        stats(&mut ui, canvas, menu);
    } else if menu.modals.car_dropdown {
        cars(&mut ui, canvas, menu);
    } else if menu.modals.folder_dropdown {
        folders(&mut ui, canvas, menu);
    } else if menu.modals.random_tracks.open {
        track_picker::touch::draw(&mut ui, canvas, menu);
    } else if let Some(info) = &preview.info {
        track_info(&mut ui, canvas, info);
    } else if menu.modals.driver_picker.is_some() {
        driver_picker::touch::draw(&mut ui, canvas, menu);
    } else if menu.modals.season_discard {
        season_discard(&mut ui, canvas);
    } else if menu.modals.race_setups.is_some() {
        season_editor::race_setups::draw_touch(&mut ui, canvas, menu);
    } else if menu.modals.replay_files.is_some() {
        browser(&mut ui, canvas, menu);
    } else if let Some(page) = menu.modals.info_page {
        match page {
            InfoPage::Help => help(&mut ui, canvas),
            InfoPage::Credits => credits::draw_touch(&mut ui, canvas),
        }
    } else {
        match menu.screen {
            setup::Screen::Home => home(&mut ui, canvas, menu),
            setup::Screen::Seasons => season_editor::hub::draw_touch(&mut ui, canvas, menu),
            _ => race(&mut ui, canvas, menu),
        }
    }
}

fn home(ui: &mut Ui, root: Entity, menu: &Menu) {
    let (body, footer) = ui.screen(root, "ReverseRally", "", None::<Action>);
    scroll(ui.commands, body, "home");
    let idle = !menu.assets_busy();
    let hero = ui.row(body, 12.);
    for (title, detail, action, selected) in [
        (
            "Race",
            "Circuit, rally, hotlap or practice",
            Action::Navigate(setup::Screen::Race),
            true,
        ),
        (
            "Seasons",
            "Calendars, points and standings",
            Action::Navigate(setup::Screen::Seasons),
            false,
        ),
    ] {
        let tile = ui.choice(hero, title, detail, idle.then_some(action), selected);
        ui.grow(tile);
        let height = ui.p(96.);
        ui.commands
            .entity(tile)
            .entry::<Node>()
            .and_modify(move |mut node| node.min_height = height);
    }
    let tools = ui.row(body, 10.);
    for (title, detail, action) in [
        ("Replays", "Watch saved sessions", Action::Replays),
        (
            "Drivers",
            "Profiles and statistics",
            Action::OpenDriverPicker(driver_picker::Mode::Profiles),
        ),
        ("Settings", "Game, graphics and sound", Action::Options),
    ] {
        let tile = ui.choice(tools, title, detail, idle.then_some(action), false);
        ui.grow(tile);
    }
    let more = ui.row(body, 10.);
    for (title, action) in [
        ("Add assets", Action::AddAssets),
        ("Refresh", Action::RefreshAssets),
        ("Help", Action::OpenHelp),
        ("Credits", Action::OpenCredits),
    ] {
        if capabilities::allows(true, action) {
            let button = ui.button(more, title, idle.then_some(action), Tone::Secondary);
            ui.grow(button);
        }
    }
    ui.note(
        footer,
        format!("Build {}", reverserally_core::BUILD_VERSION),
    );
    let spacer = ui.column(footer, 0.);
    ui.grow(spacer);
    if capabilities::allows(true, Action::Exit) {
        ui.button(footer, "Exit", Some(Action::Exit), Tone::Quiet);
    }
}
/// Leaving a changed season setup asks before discarding it.
fn season_discard(ui: &mut Ui, root: Entity) {
    use season_editor::Edit;
    let (body, footer) = ui.screen(
        root,
        "Discard this season setup?",
        "",
        Some(Action::EditSeason(Edit::KeepEditing)),
    );
    ui.note(
        body,
        "Leaving loses the calendar and its rules. Save keeps them as a setup to load later.",
    );
    ui.button(
        footer,
        "Keep editing",
        Some(Action::EditSeason(Edit::KeepEditing)),
        Tone::Secondary,
    );
    let spacer = ui.column(footer, 0.);
    ui.grow(spacer);
    ui.button(
        footer,
        "Discard",
        Some(Action::EditSeason(Edit::Discard)),
        Tone::Danger,
    );
}

/// The steps a single race's touch setup walks through: tracks, then
/// drivers, then start. The other sections wait behind Options.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Tracks,
    Drivers,
    Options,
}
impl Step {
    pub fn of(section: setup::ComponentFocus) -> Self {
        match section {
            setup::ComponentFocus::Track => Self::Tracks,
            setup::ComponentFocus::Drivers => Self::Drivers,
            _ => Self::Options,
        }
    }
}

fn race(ui: &mut Ui, root: Entity, menu: &mut Menu) {
    if menu.setup_mode == setup::Mode::Season {
        season_setup(ui, root, menu);
    } else {
        race_steps(ui, root, menu);
    }
    menu.setup_actions.clear();
}

/// Season setup keeps every section a tab away.
fn season_setup(ui: &mut Ui, root: Entity, menu: &Menu) {
    let (body, footer) = ui.screen(root, "Season setup", "", Some(Action::Back));
    sections(
        ui,
        body,
        menu,
        &[
            (setup::ComponentFocus::Track, "Tracks"),
            (setup::ComponentFocus::Drivers, "Drivers"),
            (setup::ComponentFocus::Ai, "AI"),
            (setup::ComponentFocus::Calendar, "Calendar"),
            (setup::ComponentFocus::Settings, "Race"),
            (setup::ComponentFocus::Rules, "Rules"),
        ],
    );
    summary(ui, footer, menu, true);
    setups(ui, footer, menu);
    ui.button(footer, "Settings", Some(Action::Options), Tone::Secondary);
    start(ui, footer, menu);
}

/// A single race starts in two steps, tracks then drivers, with the format
/// and the race, rules and weather settings one tap aside.
fn race_steps(ui: &mut Ui, root: Entity, menu: &Menu) {
    let step = Step::of(menu.setup_component);
    let title = match step {
        Step::Tracks if menu.multi_track() => "Choose tracks",
        Step::Tracks => "Choose a track",
        Step::Drivers => "Choose drivers",
        Step::Options => "Race options",
    };
    let (body, footer) = ui.screen(root, title, "", Some(Action::Back));
    match step {
        Step::Tracks => {
            let content = scrolling(ui, body, menu);
            tracks(ui, content, menu);
        }
        Step::Drivers => {
            let content = scrolling(ui, body, menu);
            drivers(ui, content, menu);
        }
        Step::Options => sections(
            ui,
            body,
            menu,
            &[
                (setup::ComponentFocus::Format, "Format"),
                (setup::ComponentFocus::Ai, "AI"),
                (setup::ComponentFocus::Settings, "Race"),
                (setup::ComponentFocus::Rules, "Rules"),
                (setup::ComponentFocus::Conditions, "Weather"),
            ],
        ),
    }
    summary(ui, footer, menu, step != Step::Tracks);
    match step {
        Step::Tracks => {
            if season_editor::race_setups::available(menu) {
                use season_editor::race_setups::Edit;
                ui.button(
                    footer,
                    "Load setup",
                    Some(Action::RaceSetups(Edit::Open(false))),
                    Tone::Secondary,
                );
            }
            ui.button(
                footer,
                "Track info",
                menu.track.map(Navigation::TrackInfo),
                Tone::Secondary,
            );
            ui.button(
                footer,
                "Next: drivers",
                (!menu.selected_tracks.is_empty())
                    .then_some(Navigation::Section(setup::ComponentFocus::Drivers)),
                Tone::Primary,
            );
        }
        Step::Drivers => {
            ui.button(
                footer,
                "Options",
                Some(Navigation::Section(setup::ComponentFocus::Format)),
                Tone::Secondary,
            );
            start(ui, footer, menu);
        }
        Step::Options => {
            setups(ui, footer, menu);
            ui.button(footer, "Settings", Some(Action::Options), Tone::Secondary);
            start(ui, footer, menu);
        }
    }
}

/// The section's content column, which alone scrolls.
fn scrolling(ui: &mut Ui, body: Entity, menu: &Menu) -> Entity {
    let content = ui.column(body, 10.);
    scroll(
        ui.commands,
        content,
        &format!("setup-{:?}", menu.setup_component),
    );
    ui.commands
        .entity(body)
        .remove::<ScrollPosition>()
        .entry::<Node>()
        .and_modify(|mut node| node.overflow = Overflow::clip());
    ui.commands
        .entity(content)
        .insert(ScrollPosition::default())
        .entry::<Node>()
        .and_modify(|mut node| {
            node.flex_grow = 1.;
            node.min_height = px(0);
            node.overflow = Overflow::scroll_y();
        });
    content
}

/// Tabs over the open section's content, which scrolls under them.
fn sections(ui: &mut Ui, body: Entity, menu: &Menu, sections: &[(setup::ComponentFocus, &str)]) {
    let tabs = ui.row(body, 4.);
    for &(section, name) in sections {
        let button = ui.button(
            tabs,
            name,
            Some(Navigation::Section(section)),
            if menu.setup_component.touch_section() == section {
                Tone::Selected
            } else {
                Tone::Quiet
            },
        );
        ui.grow(button);
        let padding = UiRect::axes(ui.p(4.), ui.p(10.));
        ui.commands
            .entity(button)
            .entry::<Node>()
            .and_modify(move |mut node| node.padding = padding);
    }
    let content = scrolling(ui, body, menu);
    let season = menu.setup_mode == setup::Mode::Season;
    match menu.setup_component {
        setup::ComponentFocus::Calendar | setup::ComponentFocus::Round => {
            season_editor::touch::calendar(ui, content, menu)
        }
        setup::ComponentFocus::Format if season => {
            season_editor::touch::calendar(ui, content, menu)
        }
        setup::ComponentFocus::Format => format(ui, content, menu),
        setup::ComponentFocus::Track => tracks(ui, content, menu),
        setup::ComponentFocus::Drivers => drivers(ui, content, menu),
        section => fields(ui, content, menu, section),
    }
}

/// What the setup would start: the track, the format and the field. Grows,
/// so the actions after it sit at the rail's foot.
fn summary(ui: &mut Ui, footer: Entity, menu: &Menu, drivers: bool) {
    let summary = ui.column(footer, 2.);
    ui.grow(summary);
    let tracks = menu.selected_tracks.len();
    ui.text(
        summary,
        match menu.race_track() {
            Some(track) if tracks > 1 => format!("{} + {}", track.name, tracks - 1),
            Some(track) => track.name.clone(),
            None => "Choose a track".into(),
        },
        18.,
        skin::TEXT,
    );
    ui.note(summary, format_line(menu));
    if drivers {
        let over = menu.roster.len() > menu.driver_limit();
        ui.text(
            summary,
            format!("{} / {} drivers", menu.roster.len(), menu.driver_limit()),
            16.,
            if over { skin::DANGER } else { skin::MUTED },
        );
    }
}

/// The format and its distance, such as "Circuit race · 3 laps".
fn format_line(menu: &Menu) -> String {
    let mode = mode_name(menu);
    if menu.race_length() == 0 {
        return mode.into();
    }
    let unit = match menu.distance {
        RaceDistance::Laps if menu.race_length() == 1 => "lap",
        RaceDistance::Laps => "laps",
        RaceDistance::Minutes => "min + 2 laps",
        RaceDistance::Kilometers => "km",
    };
    format!("{mode} · {} {unit}", menu.race_length())
}

/// Saving and loading the whole setup, side by side.
fn setups(ui: &mut Ui, footer: Entity, menu: &Menu) {
    if !season_editor::race_setups::available(menu) {
        return;
    }
    use season_editor::race_setups::Edit;
    let save = ui.button(
        footer,
        "Save",
        Some(Action::RaceSetups(Edit::Open(true))),
        Tone::Secondary,
    );
    let load = ui.button(
        footer,
        "Load",
        Some(Action::RaceSetups(Edit::Open(false))),
        Tone::Secondary,
    );
    ui.split(footer, vec![save, load]);
}

fn start(ui: &mut Ui, footer: Entity, menu: &Menu) {
    ui.button(
        footer,
        if menu.setup_mode == setup::Mode::Season {
            "Start season"
        } else if menu.selected_tracks.len() > 1 {
            "Start series"
        } else {
            "Start race"
        },
        menu.can_start().then_some(Action::Start),
        Tone::Primary,
    );
}
fn mode_name(menu: &Menu) -> &'static str {
    if menu.rally() {
        "Rally"
    } else if menu.race_length() > 0 {
        "Circuit race"
    } else if menu.hotlap {
        "Hotlap"
    } else {
        "Practice"
    }
}

fn format(ui: &mut Ui, parent: Entity, menu: &Menu) {
    let top = ui.row(parent, 10.);
    let mode = mode_name(menu);
    let button = ui.button(
        top,
        &format!("Format: {mode}"),
        Some(Action::RaceMode),
        Tone::Selected,
    );
    ui.grow(button);
    ui.button(
        top,
        if setup::settings(menu).game.reverse_track {
            "Reverse: on"
        } else {
            "Reverse: off"
        },
        Some(Action::ReverseTrack),
        Tone::Secondary,
    );
    if menu.race_length() > 0 {
        // Side by side when both fit, otherwise one above the other.
        let row = ui.grid(parent, 330., 12.);
        let distance = ui.card(row);
        let padding = UiRect::all(ui.p(8.));
        let gap = ui.p(4.);
        ui.commands
            .entity(distance)
            .entry::<Node>()
            .and_modify(move |mut node| {
                node.padding = padding;
                node.row_gap = gap;
            });
        ui.note(distance, "RACE DISTANCE");
        let controls = ui.row(distance, 8.);
        ui.stepper(
            controls,
            &menu.race_length().to_string(),
            (menu.race_length() > 1).then_some(Action::Laps(-1)),
            Some(Action::Laps(1)),
        );
        ui.button(
            controls,
            match menu.distance {
                RaceDistance::Laps => "laps",
                RaceDistance::Minutes => "min + 2 laps",
                RaceDistance::Kilometers => "km",
            },
            Some(Action::Distance),
            Tone::Quiet,
        );
        let qualifying = ui.card(row);
        ui.commands
            .entity(qualifying)
            .entry::<Node>()
            .and_modify(move |mut node| {
                node.padding = padding;
                node.row_gap = gap;
            });
        ui.note(qualifying, "QUALIFYING");
        let q = menu.qualifying();
        let controls = ui.row(qualifying, 8.);
        ui.stepper(
            controls,
            &q.length().length.to_string(),
            (q.enabled() && !menu.rally()).then_some(Action::QualifyingLength(-1)),
            (!menu.rally()).then_some(Action::QualifyingLength(1)),
        );
        ui.button(
            controls,
            if q.distance == QualifyingDistance::Laps {
                "laps"
            } else {
                "minutes"
            },
            (!menu.rally()).then_some(Action::QualifyingDistance),
            Tone::Quiet,
        );
    }
}
/// The narrowest track card, logical pixels: three across a phone held
/// sideways.
const TRACK_COLUMN: f32 = 168.;

fn tracks(ui: &mut Ui, parent: Entity, menu: &Menu) {
    let filters = ui.wrap(parent, 8.);
    ui.button(
        filters,
        &track_grid::folder_label(menu),
        Some(Action::OpenFolders),
        Tone::Secondary,
    );
    ui.button(
        filters,
        "Random",
        Some(Action::OpenRandomTracks),
        Tone::Secondary,
    );
    let query = &menu.track_list.query;
    ui.button(
        filters,
        &if query.is_empty() {
            "Search".into()
        } else {
            format!("Search: {}", clipped(query, 16))
        },
        Some(Action::SearchTracks),
        if query.is_empty() {
            Tone::Secondary
        } else {
            Tone::Selected
        },
    );
    if !query.is_empty() {
        ui.button(
            filters,
            "Clear search",
            Some(Action::ClearTrackSearch),
            Tone::Secondary,
        );
    }
    ui.button(
        filters,
        "Clear",
        (menu.multi_track() && !menu.selected_tracks.is_empty()).then_some(Action::ClearTracks),
        Tone::Secondary,
    );
    // A single race offers Track info in its rail.
    if menu.setup_mode == setup::Mode::Season {
        ui.button(
            filters,
            "Track info",
            menu.track.map(Navigation::TrackInfo),
            Tone::Secondary,
        );
    }
    // The section scrolls as a whole, so every listed track is drawn, in
    // as many columns as fit beside the rail.
    let crews = track_grid::needs_pit_crews(menu);
    let mut grid = parent;
    for line in track_grid::lines(menu) {
        let row = match line {
            track_grid::Line::Folder(group, count) => {
                ui.note(parent, format!("{group} ({count})"));
                grid = ui.grid(parent, TRACK_COLUMN, 8.);
                continue;
            }
            track_grid::Line::Tracks(row) => row,
        };
        for i in row {
            let track = &menu.catalog.tracks[i];
            let selected = menu.selected_tracks.iter().position(|&v| v == i);
            let mut facts = vec![if track.gr2 { "GR2" } else { "GR1" }.to_owned()];
            if crews && !track.pit_crews {
                facts.push("no pit crews".into());
            }
            if track.error.is_none() && !track.ai_route {
                facts.push("no AI route".into());
            }
            if let Some(n) = selected {
                facts.insert(0, format!("Round {}", n + 1));
            }
            if let Some(problem) = menu.track_problem(i) {
                facts.push(problem);
            }
            ui.choice(
                grid,
                &track.name,
                &facts.join(" · "),
                Some(Action::Track(i)),
                selected.is_some(),
            );
        }
    }
    if menu.catalog.tracks.is_empty() {
        ui.note(parent, "No tracks. Import a track from Home.");
    } else if menu.tracks().is_empty() {
        ui.note(parent, "No track matches the search in the shown folders.");
    }
}
fn drivers(ui: &mut Ui, parent: Entity, menu: &Menu) {
    let controls = ui.wrap(parent, 8.);
    ui.button(
        controls,
        "Add human",
        driver_picker::can_add(menu, driver_picker::Kind::Human)
            .then_some(Action::QuickAddDriver(driver_picker::Kind::Human)),
        Tone::Secondary,
    );
    ui.button(
        controls,
        "Add AI",
        driver_picker::can_add(menu, driver_picker::Kind::Ai)
            .then_some(Action::QuickAddDriver(driver_picker::Kind::Ai)),
        Tone::Secondary,
    );
    ui.button(
        controls,
        "Profiles",
        Some(Action::OpenDriverPicker(driver_picker::Mode::Profiles)),
        Tone::Secondary,
    );
    if !menu.rally() {
        ui.button(
            controls,
            if setup::settings(menu).game.extended_starting_grid {
                "Extended grid: on"
            } else {
                "Extended grid: off"
            },
            Some(Action::RaceSetting(setup::extended_grid_setting(), 1)),
            Tone::Secondary,
        );
    }
    // The rail counts the drivers against the limit.
    if menu.roster.len() > menu.driver_limit() {
        ui.text(
            parent,
            "Reduce drivers or enable extended grid.",
            17.,
            skin::DANGER,
        );
    }
    for &i in menu
        .roster
        .iter()
        .skip(menu.roster_page() * ROSTER_ROWS)
        .take(ROSTER_ROWS)
    {
        roster_driver(ui, parent, menu, i);
    }
    if menu.roster.is_empty() {
        ui.note(parent, "Add a driver to get started.");
    }
    pager(
        ui,
        parent,
        menu.roster_page(),
        menu.roster.len(),
        ROSTER_ROWS,
        Action::RosterPage,
    );
}

/// One racing driver on one line: the car picture, which changes the car,
/// the name, which opens the profile, statistics and removal. An AI driver
/// adds its ratings, whose steppers open under the line for one driver at a
/// time; a human shows the adaptive level instead.
fn roster_driver(ui: &mut Ui, parent: Entity, menu: &Menu, i: usize) {
    let driver = &menu.drivers[i];
    let card = ui.card(parent);
    let padding = UiRect::all(ui.p(8.));
    let gap = ui.p(8.);
    ui.commands
        .entity(card)
        .entry::<Node>()
        .and_modify(move |mut node| {
            node.padding = padding;
            node.row_gap = gap;
        });
    let row = ui.row(card, 8.);
    let car_button = ui.button(row, "", Some(Action::OpenCars(i)), Tone::Secondary);
    let (size, inset) = (ui.p(64.), ui.p(4.));
    ui.commands
        .entity(car_button)
        .entry::<Node>()
        .and_modify(move |mut node| {
            node.width = size;
            node.align_self = AlignSelf::Stretch;
            node.padding = UiRect::all(inset);
        });
    match menu.roster_car_images.iter().find(|(p, _)| *p == i) {
        Some((_, handle)) => image(ui, car_button, handle, 52.),
        None => {
            ui.text(car_button, "Car", 17., skin::TEXT);
        }
    }
    let car = menu
        .catalog
        .cars
        .iter()
        .find(|c| c.path == driver.car && c.index == driver.car_index)
        .map_or("Choose car", |c| c.name.as_str());
    let ai = driver.controller == "ai";
    let detail = match (!ai).then(|| setup::human_level(menu, i)).flatten() {
        Some(level) => format!("{car} · Level {level}"),
        None => car.to_owned(),
    };
    let name = ui.choice(
        row,
        &driver.name,
        &detail,
        Some(Action::RosterDriver(i)),
        false,
    );
    ui.grow(name);
    // Pace or skill, then the GR2 ratings the race allows changing.
    let mut ratings = Vec::new();
    if let Some((skill, steps)) = setup::skill_stepper(menu, i) {
        let name = if menu.dynamic_skills() {
            "Pace"
        } else {
            "Skill"
        };
        ratings.push((name, skill.to_string(), steps));
    }
    for (name, consistency) in [("Consistency", true), ("Aggression", false)] {
        if let Some((value, steps, overridden)) = setup::rating_stepper(menu, i, consistency) {
            let value = if overridden {
                format!("{value} (race)")
            } else {
                value.to_string()
            };
            ratings.push((name, value, steps));
        }
    }
    let open = ai && !ratings.is_empty() && menu.touch_ratings == Some(i);
    if ai && !ratings.is_empty() {
        let values: Vec<_> = ratings.iter().map(|(_, value, _)| value.as_str()).collect();
        let toggle = ui.choice(
            row,
            "Ratings",
            &values.join(" · "),
            Some(Navigation::Ratings(i)),
            open,
        );
        let width = ui.p(120.);
        ui.commands
            .entity(toggle)
            .entry::<Node>()
            .and_modify(move |mut node| node.width = width);
    }
    ui.button(row, "Stats", Some(Action::DriverStats(i)), Tone::Secondary);
    ui.button(
        row,
        "Remove",
        Some(Action::RemoveRaceDriver(i)),
        Tone::Danger,
    );
    if !open {
        return;
    }
    // Each rating's name above its stepper keeps all three on one line.
    let steppers = ui.wrap(card, 12.);
    for (name, value, [minus, plus]) in ratings {
        let group = ui.column(steppers, 2.);
        ui.note(group, name);
        let controls = ui.row(group, 4.);
        let width = if value.len() > 3 { 82. } else { 52. };
        ui.stepper_sized(controls, &value, width, minus, plus);
    }
}
fn fields(ui: &mut Ui, parent: Entity, menu: &Menu, section: setup::ComponentFocus) {
    for index in setup::touch::fields(menu, section) {
        let (value, enabled) = setup::touch::value(menu, index);
        let field = crate::options::RACE[index];
        let card = ui.card(parent);
        let row = ui.row(card, 12.);
        let label = ui.column(row, 3.);
        ui.grow(label);
        ui.text(label, field.name, 20., skin::TEXT);
        ui.note(
            label,
            if enabled {
                field.help
            } else {
                "This option follows the current race format."
            },
        );
        ui.stepper(
            row,
            &value,
            enabled.then_some(Action::RaceSetting(index, -1)),
            enabled.then_some(Action::RaceSetting(index, 1)),
        );
    }
    if section.touch_section() == setup::ComponentFocus::Rules
        && menu.setup_mode == setup::Mode::Season
    {
        points(ui, parent, menu);
    }
}

/// Season setup edits the points each position and bonus earns.
fn points(ui: &mut Ui, parent: Entity, menu: &Menu) {
    let points = setup::settings(menu).points;
    ui.title(parent, "Points");
    let positions = points
        .positions
        .iter()
        .enumerate()
        .map(|(i, &value)| (setup::place(i + 1), value));
    let bonuses = [
        ("Fastest lap", points.fastest_lap),
        ("Led a lap", points.lead_lap),
        ("Most laps led", points.most_laps_led),
        ("Pole", points.pole),
    ]
    .map(|(name, value)| (name.to_owned(), value));
    for (field, (name, value)) in positions.chain(bonuses).enumerate() {
        let card = ui.card(parent);
        let row = ui.row(card, 12.);
        let label = ui.text(row, &name, 20., skin::TEXT);
        ui.grow(label);
        ui.stepper(
            row,
            &value.to_string(),
            (value > 0).then_some(Action::RacePoints(field, -1)),
            (value < 100).then_some(Action::RacePoints(field, 1)),
        );
    }
}
pub fn pager(
    ui: &mut Ui,
    parent: Entity,
    page: usize,
    count: usize,
    size: usize,
    action: fn(i32) -> Action,
) {
    if count <= size {
        return;
    }
    let row = ui.row(parent, 10.);
    ui.button(
        row,
        "Previous",
        (page > 0).then_some(action(-1)),
        Tone::Secondary,
    );
    ui.note(row, format!("{} / {}", page + 1, count.div_ceil(size)));
    ui.button(
        row,
        "Next",
        ((page + 1) * size < count).then_some(action(1)),
        Tone::Secondary,
    );
}
fn cars(ui: &mut Ui, root: Entity, menu: &Menu) {
    let (body, footer) = ui.screen(root, "Choose car", "", Some(Action::CloseCars));
    scroll(ui.commands, body, "cars");
    let row = ui.row(body, 12.);
    ui.commands
        .entity(row)
        .entry::<Node>()
        .and_modify(|mut node| node.align_items = AlignItems::Start);
    let list = ui.column(row, 8.);
    ui.grow(list);
    let files = menu.car_files();
    let pack = files
        .get(menu.modals.car_file)
        .map(|&i| menu.car_file_label(i));
    // The pack name wraps under its label in a narrow column.
    let (title, detail) = match (menu.modals.car_tier, pack) {
        (true, Some(pack)) => ("Car pack", pack),
        (true, None) => ("Choose car pack", String::new()),
        (false, _) => ("Back to cars", String::new()),
    };
    ui.choice(
        list,
        title,
        &detail,
        (!files.is_empty()).then_some(Action::ChooseCarPack),
        false,
    );
    let entries = if menu.modals.car_tier {
        menu.file_cars()
    } else {
        files.clone()
    };
    if entries.is_empty() {
        ui.note(list, "No cars available");
    }
    for (cell, &i) in entries
        .iter()
        .skip(menu.car_page * CAR_ROWS)
        .take(CAR_ROWS)
        .enumerate()
    {
        let car = &menu.picker_cars()[i];
        if menu.modals.car_tier {
            ui.choice(
                list,
                &car_label(car),
                &car.group,
                Some(Action::Car(i)),
                menu.car == Some(i),
            );
        } else {
            let file = menu.car_page * CAR_ROWS + cell;
            let count = menu
                .picker_cars()
                .iter()
                .filter(|other| other.path == car.path)
                .count();
            let label = menu.car_file_label(i);
            let cars = format!("{count} {}", if count == 1 { "car" } else { "cars" });
            ui.choice(
                list,
                &label,
                &if car.group == label {
                    cars
                } else {
                    format!("{} · {cars}", car.group)
                },
                Some(Action::CarFile(file)),
                menu.modals.car_file == file,
            );
        }
    }
    pager(
        ui,
        list,
        menu.car_page,
        entries.len(),
        CAR_ROWS,
        Action::Cars,
    );
    let detail = ui.card(row);
    ui.grow(detail);
    let padding = UiRect::all(ui.p(8.));
    let gap = ui.p(4.);
    ui.commands
        .entity(detail)
        .entry::<Node>()
        .and_modify(move |mut node| {
            node.padding = padding;
            node.row_gap = gap;
        });
    if !menu.modals.car_tier {
        pack_overview(ui, detail, menu);
    } else if let Some(car) = menu.car.and_then(|i| menu.picker_cars().get(i)) {
        ui.title(detail, car_label(car));
        ui.note(detail, &car.group);
        // The options go under the preview when the card is too narrow.
        let content = ui.wrap(detail, 10.);
        if let Some(handle) = &menu.modals.car_preview_image {
            image(ui, content, handle, 96.);
        }
        let detail = ui.column(content, 6.);
        let width = ui.p(190.);
        ui.commands
            .entity(detail)
            .entry::<Node>()
            .and_modify(move |mut node| {
                node.flex_grow = 1.;
                node.min_width = width;
            });
        if !menu.modals.car_preview_notice.is_empty() {
            ui.note(detail, &menu.modals.car_preview_notice);
        }
        let options = menu.car_options_available();
        if options {
            let tabs = ui.row(detail, 8.);
            for (title, stats) in [("Options", false), ("Stats", true)] {
                let tab = ui.button(
                    tabs,
                    title,
                    Some(Action::CarPanel(stats)),
                    if menu.modals.car_stats == stats {
                        Tone::Selected
                    } else {
                        Tone::Secondary
                    },
                );
                ui.grow(tab);
            }
        }
        if options && !menu.modals.car_stats {
            for (choice, value) in menu.car_style_rows() {
                let row = ui.row(detail, 8.);
                let label = ui.text(row, choice.name(), 17., skin::MUTED);
                ui.grow(label);
                ui.button(row, &value, Some(Action::CarStyle(choice)), Tone::Secondary);
            }
        } else if let Some(rows) = menu.car.and_then(|i| menu.car_rows(i)) {
            for stat in rows {
                let row = ui.row(detail, 8.);
                let label = ui.text(row, stat.short_name, 17., skin::MUTED);
                ui.grow(label);
                ui.text(row, stat.value, 18., skin::TEXT);
            }
        } else {
            ui.note(detail, "Stats unavailable");
        }
    }
    if menu.roster_car_to_match().is_some() {
        ui.button(
            footer,
            "Give everyone this car",
            Some(Action::MatchRosterCars),
            Tone::Secondary,
        );
        ui.button(
            footer,
            "Random from this pack",
            Some(Action::MatchRosterPack),
            Tone::Secondary,
        );
    } else {
        ui.note(footer, "Tap a car to assign it to this driver.");
    }
    let spacer = ui.column(footer, 0.);
    ui.grow(spacer);
    ui.button(footer, "Done", Some(Action::CloseCars), Tone::Primary);
}
pub fn image(ui: &mut Ui, parent: Entity, handle: &Handle<Image>, size: f32) {
    ui.commands.spawn((
        ImageNode::new(handle.clone()),
        Node {
            width: ui.p(size),
            height: ui.p(size),
            align_self: AlignSelf::Center,
            ..default()
        },
        ChildOf(parent),
    ));
}
/// A car's name with the desktop picker's markers: [HD] for a high-detail
/// model and * for a car that cannot race.
fn car_label(car: &Entry) -> String {
    format!(
        "{}{}{}",
        car.name,
        if car.hd { " [HD]" } else { "" },
        if car.error.is_some() { " *" } else { "" }
    )
}

/// The cars of the pack the picker is on, with their thumbnails.
fn pack_overview(ui: &mut Ui, parent: Entity, menu: &Menu) {
    let cars = menu.file_cars();
    ui.title(parent, "Cars in this pack");
    let page = menu.modals.car_overview_page;
    for &i in cars.iter().skip(page * CAR_ROWS).take(CAR_ROWS) {
        let car = &menu.picker_cars()[i];
        let row = ui.row(parent, 10.);
        if let Some(handle) = menu
            .modals
            .car_file_images
            .iter()
            .find(|(index, _)| *index == car.index)
            .and_then(|(_, image)| image.as_ref())
        {
            image(ui, row, handle, 40.);
        }
        let name = ui.text(row, car_label(car), 18., skin::TEXT);
        ui.grow(name);
    }
    pager(ui, parent, page, cars.len(), CAR_ROWS, Action::CarOverview);
    if !menu.modals.car_file_notice.is_empty() {
        ui.note(parent, &menu.modals.car_file_notice);
    }
}
/// At most `limit` characters, ending in an ellipsis when cut.
fn clipped(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        value.into()
    } else {
        format!("{}…", value.chars().take(limit - 1).collect::<String>())
    }
}
fn folders(ui: &mut Ui, root: Entity, menu: &Menu) {
    let (body, footer) = ui.screen(root, "Track folders", "", Some(Action::CloseFolders));
    scroll(ui.commands, body, "folders");
    let search = ui.row(body, 8.);
    let query = &menu.modals.folder_query;
    let button = ui.button(
        search,
        &if query.is_empty() {
            "Search folders".into()
        } else {
            format!("Search: {}", clipped(query, 24))
        },
        Some(Action::SearchFolders),
        Tone::Secondary,
    );
    ui.grow(button);
    if !query.is_empty() {
        ui.button(
            search,
            "Clear",
            Some(Action::ClearFolderSearch),
            Tone::Secondary,
        );
    }
    let matches = track_grid::folder_matches(menu);
    if matches.is_empty() {
        ui.note(body, "No folder matches");
    }
    for row in matches {
        let line = ui.row(body, 8.);
        let shown = track_grid::folder_shown(menu, row);
        let choice = ui.choice(
            line,
            track_grid::folder_name(menu, row),
            &track_grid::tracks_label(track_grid::folder_track_count(menu, row)),
            Some(Action::SelectFolder(row)),
            shown,
        );
        ui.grow(choice);
        // Shown folders combine, as Shift-clicking does on desktop.
        if row > 0 {
            ui.button(
                line,
                if shown { "Hide" } else { "Also show" },
                Some(Action::AddFolder(row)),
                Tone::Secondary,
            );
        }
    }
    ui.note(
        footer,
        format!("Showing {}", track_grid::folder_label(menu)),
    );
    let spacer = ui.column(footer, 0.);
    ui.grow(spacer);
    ui.button(footer, "Done", Some(Action::CloseFolders), Tone::Primary);
}
fn browser(ui: &mut Ui, root: Entity, menu: &Menu) {
    let files = menu.modals.replay_files.as_ref().unwrap();
    let (body, footer) = ui.screen(root, "Replays", "", Some(Action::CloseReplays));
    scroll(ui.commands, body, "browser");
    let page = menu.modals.replay_page;
    if files.is_empty() {
        ui.note(body, "Your recorded sessions will appear here.");
    }
    for (i, path) in files.iter().enumerate().skip(page * 10).take(10) {
        // The file and its size, as the desktop browser lists them.
        let size = path.metadata().map_or(0, |m| m.len());
        ui.choice(
            body,
            &path.file_stem().unwrap_or_default().to_string_lossy(),
            &format!(
                "{}  ·  {:.2} MiB",
                path.file_name().unwrap_or_default().to_string_lossy(),
                size as f64 / 1048576.
            ),
            Some(Action::Replay(i)),
            false,
        );
    }
    pager(ui, footer, page, files.len(), 10, Action::ReplayPage);
}
fn help(ui: &mut Ui, root: Entity) {
    let (body, footer) = ui.screen(root, "How to play", "", Some(Action::CloseInfo));
    scroll(ui.commands, body, "help");
    for (title, detail) in [
        (
            "Drive",
            "Use both thumbs. The left arrows steer; the right arrows accelerate and brake.",
        ),
        (
            "Pause",
            "Tap the menu button or Android Back. Resume restarts the countdown.",
        ),
        (
            "Your collection",
            "Use Add assets to import cars, tracks, palettes and sound packs.",
        ),
        (
            "Race setup",
            "Select tracks and drivers, then set the format, rules and weather.",
        ),
        (
            "Replays and rewind",
            "Sessions are recorded automatically. Enable Rewind in the rules before starting a new session.",
        ),
    ] {
        let card = ui.card(body);
        ui.title(card, title);
        ui.note(card, detail);
    }
    ui.button(footer, "Done", Some(Action::CloseInfo), Tone::Primary);
}
fn track_info(ui: &mut Ui, root: Entity, info: &reverserally_core::preview::Info) {
    let (body, footer) = ui.screen(
        root,
        &info.name,
        "",
        (!info.resetting).then_some(Action::ClosePreview),
    );
    scroll(ui.commands, body, "track-info");
    let row = ui.row(body, 16.);
    if let Some(handle) = &info.image {
        image(ui, row, handle, 144.);
    } else {
        // Loading, or why the preview could not be drawn.
        let (width, height) = (ui.p(144.), ui.p(144.));
        let status = ui.column(row, 0.);
        ui.commands
            .entity(status)
            .entry::<Node>()
            .and_modify(move |mut node| {
                node.width = width;
                node.min_height = height;
                node.justify_content = JustifyContent::Center;
            });
        ui.note(status, &info.status);
    }
    let details = ui.column(row, 8.);
    ui.grow(details);
    ui.note(
        details,
        if info.author.is_empty() {
            "Author unknown".into()
        } else {
            format!("By {}", info.author)
        },
    );
    ui.text(
        details,
        info.lap_length_meters
            .map_or("Track length unavailable".into(), |m| format!("{m} metres")),
        22.,
        skin::TEXT,
    );
    if !info.baseline.value.is_empty() {
        // With lap history choosing the baseline, the course's factor on the
        // player's base skill; the roster shows the base.
        let title = if info.baseline.adaptive {
            "Track factor"
        } else {
            "AI baseline"
        };
        ui.note(details, format!("{title} {}", info.baseline.value));
        ui.note(details, &info.baseline.detail);
    }
    let records = ui.card(body);
    ui.title(
        records,
        if info.reverse {
            "Track record · reverse laps"
        } else {
            "Track record"
        },
    );
    if let Some(record) = info.track_record() {
        let line = ui.row(records, 12.);
        if let Some(handle) = &info.record_car_image {
            image(ui, line, handle, 72.);
        }
        let text = ui.column(line, 4.);
        ui.grow(text);
        ui.text(
            text,
            format!("{}  {}", record.time_text(), record.driver),
            22.,
            skin::TEXT,
        );
        ui.note(
            text,
            format!(
                "{} / {}",
                record.date.as_deref().unwrap_or("Date unknown"),
                record.car_name.as_deref().unwrap_or("Car unknown")
            ),
        );
    } else if info.record_notice == "Loading records..." {
        ui.note(records, "Loading records...");
    } else {
        ui.note(records, "No record yet");
    }
    ui.title(records, "Best times");
    let times = info.best_times();
    if times.is_empty() {
        ui.note(records, "No times yet");
    }
    for (name, time) in times {
        let row = ui.row(records, 12.);
        let label = ui.text(row, name, 18., skin::MUTED);
        ui.grow(label);
        ui.text(row, time, 20., skin::TEXT);
    }
    if let Some(description) = &info.description {
        let card = ui.card(body);
        ui.text(card, description, 18., skin::TEXT);
    }
    let unavailable = info.image.is_some() && !info.records.available;
    for notice in [
        info.notice.as_str(),
        info.record_notice.as_str(),
        if unavailable {
            "Track records unavailable"
        } else {
            ""
        },
    ] {
        if !notice.is_empty() {
            ui.note(body, notice);
        }
    }
    ui.button(
        footer,
        "Reset records",
        info.can_reset().then_some(Action::ResetRecords),
        Tone::Danger,
    );
    // Recalibrating only applies while lap history sets the AI baseline.
    if info.baseline.adaptive {
        ui.button(
            footer,
            "Recalibrate AI",
            info.can_recalibrate().then_some(Action::RecalibrateAi),
            Tone::Secondary,
        );
    }
    let spacer = ui.column(footer, 0.);
    ui.grow(spacer);
    ui.button(
        footer,
        "Done",
        (!info.resetting).then_some(Action::ClosePreview),
        Tone::Primary,
    );
}
fn stats(ui: &mut Ui, root: Entity, menu: &Menu) {
    let i = menu.modals.driver_stats.unwrap();
    let driver = &menu.drivers[i];
    let (body, footer) = ui.screen(root, &driver.name, "", Some(Action::CloseDriverStats));
    scroll(ui.commands, body, "stats");
    if menu.modals.stats_reset_confirm {
        ui.title(body, "Reset this driver's statistics?");
        ui.note(body,"Race and season results in this profile will be cleared. The driver name, car and controls stay the same.");
        ui.button(
            footer,
            "Keep statistics",
            Some(Action::CancelStatsReset),
            Tone::Primary,
        );
        ui.button(
            footer,
            "Reset statistics",
            Some(Action::ConfirmStatsReset),
            Tone::Danger,
        );
        return;
    }

    ui.title(body, format!("{} races", driver.statistics.races()));
    let card = ui.card(body);
    for (title, value) in [
        ("Seasons", driver.statistics.seasons()),
        ("Races", driver.statistics.races()),
        ("Points", driver.statistics.total_points),
        ("Fastest laps", driver.statistics.fastest_laps),
        ("Pole positions", driver.statistics.pole_positions),
    ] {
        let row = ui.row(card, 12.);
        let label = ui.text(row, title, 20., skin::MUTED);
        ui.grow(label);
        ui.text(row, value.to_string(), 24., skin::TEXT);
    }
    let card = ui.card(body);
    ui.title(card, "Finishing positions");
    for place in 0..MAX_DRIVERS {
        let row = ui.row(card, 12.);
        let label = ui.text(row, format!("Place {}", place + 1), 18., skin::TEXT);
        ui.grow(label);
        ui.note(
            row,
            format!(
                "{} races / {} seasons",
                driver.statistics.finishes[place], driver.statistics.season_finishes[place]
            ),
        );
    }
    ui.note(body, &menu.modals.stats_notice);
    ui.button(
        footer,
        "Edit profile",
        Some(Action::OpenProfile(i)),
        Tone::Secondary,
    );
    ui.button(
        footer,
        "Reset statistics",
        Some(Action::ResetDriverStats),
        Tone::Danger,
    );
}
fn restore_scroll(
    mut panels: Query<(&ScrollKey, &mut ScrollPosition), Added<ScrollKey>>,
    memory: Res<ScrollMemory>,
) {
    for (key, mut position) in &mut panels {
        if let Some(&offset) = memory.0.get(&key.0) {
            position.y = offset;
        }
    }
}

#[derive(Resource, Default)]
struct ScrollMemory(std::collections::BTreeMap<String, f32>);
#[derive(Default)]
struct Gesture {
    finger: Option<u64>,
    start: Vec2,
    last: Vec2,
    button: Option<Entity>,
    scroll: Option<Entity>,
    dragged: bool,
}

/// What decides whether the menu owns touch input: an Android menu with no
/// race running behind it.
#[derive(SystemParam)]
struct TouchOwner<'w> {
    menu: Option<Res<'w, Menu>>,
    editor: Option<Res<'w, crate::options::Editor>>,
    simulation: Option<NonSend<'w, reverserally_core::simulation::Simulation>>,
    flow: Option<Res<'w, reverserally_core::race_flow::Flow>>,
}

type PressTarget = (
    Entity,
    &'static mut Interaction,
    &'static ComputedNode,
    &'static UiGlobalTransform,
);
type ScrollPanel = (
    Entity,
    &'static mut ScrollPosition,
    &'static ComputedNode,
    &'static UiGlobalTransform,
    &'static ScrollKey,
);

/// The menu nodes a touch can press, drag or scroll, and their stacking.
#[derive(SystemParam)]
struct TouchTargets<'w, 's> {
    actions: Query<'w, 's, PressTarget, (With<Button>, Without<skin::DragControl>)>,
    panels: Query<'w, 's, ScrollPanel>,
    dragging:
        Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform), With<skin::DragControl>>,
    parents: Query<'w, 's, &'static ChildOf>,
    layers: Query<'w, 's, &'static bevy::ui::ComputedStackIndex>,
}

/// Mouse wheel scrolling and the scroll positions panels reopen at.
#[derive(SystemParam)]
struct Scrolling<'w, 's> {
    wheel: MessageReader<'w, 's, bevy::input::mouse::MouseWheel>,
    memory: ResMut<'w, ScrollMemory>,
}

fn gestures(
    owner: TouchOwner,
    touches: Option<Res<Touches>>,
    window: Single<&Window>,
    scale: Option<Res<UiScale>>,
    mut gesture: Local<Gesture>,
    targets: TouchTargets,
    scrolling: Scrolling,
) {
    let TouchOwner {
        menu,
        editor,
        simulation,
        flow,
    } = owner;
    let TouchTargets {
        mut actions,
        mut panels,
        dragging,
        parents,
        layers,
    } = targets;
    let Scrolling {
        mut wheel,
        mut memory,
    } = scrolling;
    let wheel_delta: f32 = wheel
        .read()
        .map(|event| {
            -event.y
                * if event.unit == bevy::input::mouse::MouseScrollUnit::Line {
                    48.
                } else {
                    1.
                }
        })
        .sum();
    if menu.is_none_or(|menu| !menu.android_app()) {
        return;
    }
    if simulation.is_some()
        && editor.is_none_or(|editor| !editor.open)
        && flow.is_none_or(|flow| {
            matches!(
                flow.phase,
                reverserally_core::race_flow::Phase::Racing
                    | reverserally_core::race_flow::Phase::Countdown
                    | reverserally_core::race_flow::Phase::Preparing
            )
        })
    {
        return;
    }
    let scale = scale.map_or(1., |s| s.0).max(0.01);
    let contains = |node: &ComputedNode, transform: &UiGlobalTransform, point: Vec2| {
        Rect::from_center_size(transform.affine().translation, node.size())
            .contains(point * window.scale_factor())
    };
    if wheel_delta != 0.
        && let Some(pointer) = window.cursor_position()
    {
        let target = panels
            .iter()
            .filter(|(_, _, node, transform, _)| contains(node, transform, pointer))
            .max_by_key(|(entity, ..)| layers.get(*entity).map_or(0, |index| index.0))
            .map(|(entity, ..)| entity);
        if let Some(entity) = target
            && let Ok((_, mut position, node, _, key)) = panels.get_mut(entity)
        {
            let max =
                ((node.content_size().y - node.size().y) * node.inverse_scale_factor()).max(0.);
            position.y = (position.y + wheel_delta / scale).clamp(0., max);
            memory.0.insert(key.0.clone(), position.y);
        }
    }
    let Some(touches) = touches else {
        return;
    };
    if !window.focused || touches.iter().count() > 1 {
        *gesture = Gesture::default();
        for (_, mut interaction, ..) in &mut actions {
            if *interaction == Interaction::Pressed {
                *interaction = Interaction::None;
            }
        }
        return;
    }
    if gesture.finger.is_none()
        && window.focused
        && touches.iter().count() == 1
        && let Some(touch) = touches.iter_just_pressed().next()
    {
        if dragging
            .iter()
            .any(|(node, transform)| contains(node, transform, touch.position()))
        {
            return;
        }
        gesture.finger = Some(touch.id());
        gesture.start = touch.position();
        gesture.last = touch.position();
        gesture.dragged = false;
        gesture.button = actions
            .iter()
            .filter(|(_, interaction, ..)| **interaction == Interaction::Pressed)
            .max_by_key(|(entity, ..)| layers.get(*entity).map_or(0, |index| index.0))
            .map(|(entity, ..)| entity);
        gesture.scroll = None;
        let mut parent = gesture.button;
        while let Some(entity) = parent {
            if panels.contains(entity) {
                gesture.scroll = Some(entity);
                break;
            }
            parent = parents.get(entity).ok().map(|p| p.parent());
        }
        if gesture.scroll.is_none() {
            gesture.scroll = panels
                .iter()
                .filter(|(_, _, node, transform, _)| contains(node, transform, touch.position()))
                .max_by_key(|(entity, ..)| layers.get(*entity).map_or(0, |index| index.0))
                .map(|(entity, ..)| entity);
        }
    }
    if gesture.finger.is_none() && touches.iter().next().is_some() {
        // Focus loss and a second finger cancel the tap until every finger lifts.
        for (_, mut interaction, ..) in &mut actions {
            if *interaction == Interaction::Pressed {
                *interaction = Interaction::None;
            }
        }
    }
    if let Some(id) = gesture.finger {
        for (_, mut interaction, ..) in &mut actions {
            if *interaction == Interaction::Pressed {
                *interaction = Interaction::None;
            }
        }
        if let Some(touch) = touches.get_pressed(id) {
            let point = touch.position();
            gesture.dragged |= point.distance(gesture.start) > 10.;
            if gesture.dragged
                && let Some(entity) = gesture.scroll
                && let Ok((_, mut position, node, _, key)) = panels.get_mut(entity)
            {
                let max =
                    ((node.content_size().y - node.size().y) * node.inverse_scale_factor()).max(0.);
                position.y = (position.y + (gesture.last.y - point.y) / scale).clamp(0., max);
                memory.0.insert(key.0.clone(), position.y);
            }
            gesture.last = point;
        } else {
            if !gesture.dragged
                && let Some(touch) = touches.iter_just_released().find(|touch| touch.id() == id)
                && let Some(entity) = gesture.button
                && let Ok((_, mut interaction, node, transform)) = actions.get_mut(entity)
                && contains(node, transform, touch.position())
            {
                *interaction = Interaction::Pressed;
            }
            *gesture = Gesture::default();
        }
    }
}

/// What Android's native text dialog edits.
#[cfg(feature = "android-spike")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextTarget {
    Profile,
    Setup,
    Season,
    TrackSearch,
    FolderSearch,
    RandomCount,
}

/// The text a screen asks to edit: its target, dialog title, current text,
/// length limit and whether it takes digits only.
#[cfg(feature = "android-spike")]
pub fn text_request(menu: &Menu) -> Option<(TextTarget, &'static str, String, i32, bool)> {
    if let Some((value, limit)) = profile_editor::touch::touch_text(menu) {
        return Some((TextTarget::Profile, "Driver name", value, limit, false));
    }
    if menu.modals.race_setups.is_some() {
        return season_editor::race_setups::touch_text(menu)
            .map(|value| (TextTarget::Setup, "Setup name", value, 40, false));
    }
    if let Some(value) = season_editor::touch::touch_text(menu) {
        return Some((TextTarget::Season, "Season name", value, 40, false));
    }
    if menu.track_list.typing {
        let query = menu.track_list.query.clone();
        return Some((TextTarget::TrackSearch, "Search tracks", query, 64, false));
    }
    if menu.modals.folder_typing {
        let query = menu.modals.folder_query.clone();
        return Some((TextTarget::FolderSearch, "Search folders", query, 64, false));
    }
    track_picker::touch::touch_text(menu)
        .map(|value| (TextTarget::RandomCount, "Track count", value, 4, true))
}

/// Applies the dialog's text, or none when it was cancelled, and ends the edit.
#[cfg(feature = "android-spike")]
pub fn finish_text(menu: &mut Menu, target: TextTarget, value: Option<String>) {
    match target {
        TextTarget::Profile => profile_editor::touch::finish_touch_text(menu, value),
        TextTarget::Setup => season_editor::race_setups::finish_touch_text(menu, value),
        TextTarget::Season => season_editor::touch::finish_touch_text(menu, value),
        TextTarget::TrackSearch => track_grid::finish_touch_search(menu, value),
        TextTarget::FolderSearch => track_grid::finish_touch_folder_search(menu, value),
        TextTarget::RandomCount => track_picker::touch::finish_touch_count(menu, value),
    }
}

#[cfg(target_os = "android")]
fn text_input(menu: Option<ResMut<Menu>>, mut pending: Local<Option<TextTarget>>) {
    let Some(mut menu) = menu else {
        return;
    };
    if !menu.android_app() {
        return;
    }
    if let Some(target) = *pending {
        match reverserally_core::android::documents::poll_text() {
            Ok(Some(value)) => {
                finish_text(&mut menu, target, value);
                *pending = None;
            }
            Ok(None) => (),
            Err(error) => {
                menu.report_error(format!("Read text input: {error:#}"));
                *pending = None;
            }
        }
        return;
    }
    if let Some((target, title, value, limit, numeric)) = text_request(&menu) {
        match reverserally_core::android::documents::begin_text(title, &value, limit, numeric) {
            Ok(()) => *pending = Some(target),
            Err(error) => {
                finish_text(&mut menu, target, None);
                menu.report_error(format!("Open text input: {error:#}"));
            }
        }
    }
}

#[cfg(all(test, feature = "android-spike"))]
mod tests {
    use super::*;
    use bevy::input::touch::{TouchInput, TouchPhase, touch_screen_input_system};

    #[test]
    fn tab_navigation_preserves_the_race_draft_and_track_info_opens_the_selected_track() {
        let fixture = reverserally_core::android::tests::Fixture::new();
        let args = reverserally_core::android::app_configuration(fixture.0.clone()).unwrap();
        let menu = launch::prepare_menu(&args).unwrap();
        let roster = menu.roster.clone();
        let tracks = menu.selected_tracks.clone();
        let track_name = menu.catalog.tracks[0].name.clone();
        let mut app = App::new();
        app.insert_resource(menu)
            .init_resource::<reverserally_core::preview::State>()
            .add_systems(Update, navigate);
        app.world_mut().spawn(Window {
            focused: true,
            ..default()
        });
        let button = app
            .world_mut()
            .spawn((
                Interaction::Pressed,
                Navigation::Section(setup::ComponentFocus::Rules),
            ))
            .id();
        app.update();
        let menu = app.world().resource::<Menu>();
        assert_eq!(menu.setup_component, setup::ComponentFocus::Rules);
        assert_eq!(menu.roster, roster);
        assert_eq!(menu.selected_tracks, tracks);
        app.world_mut()
            .entity_mut(button)
            .insert((Interaction::None, Navigation::TrackInfo(0)));
        app.update();
        app.world_mut()
            .entity_mut(button)
            .insert(Interaction::Pressed);
        app.update();
        assert_eq!(
            app.world()
                .resource::<reverserally_core::preview::State>()
                .info
                .as_ref()
                .unwrap()
                .name,
            track_name
        );
        assert_eq!(app.world().resource::<Menu>().roster, roster);
        assert_eq!(app.world().resource::<Menu>().selected_tracks, tracks);
    }

    #[test]
    fn swipes_scroll_without_activating_buttons_and_taps_activate_on_release() {
        let fixture = reverserally_core::android::tests::Fixture::new();
        let args = reverserally_core::android::app_configuration(fixture.0.clone()).unwrap();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(launch::prepare_menu(&args).unwrap())
            .insert_resource(UiScale(1.))
            .init_resource::<Touches>()
            .init_resource::<ScrollMemory>()
            .add_message::<TouchInput>()
            .add_message::<bevy::input::mouse::MouseWheel>()
            .add_systems(PreUpdate, touch_screen_input_system)
            .add_systems(Update, gestures);
        let window = app
            .world_mut()
            .spawn(Window {
                focused: true,
                ..default()
            })
            .id();
        let panel = app
            .world_mut()
            .spawn((
                ScrollKey("Test".into()),
                ScrollPosition::default(),
                ComputedNode {
                    size: Vec2::new(400., 200.),
                    content_size: Vec2::new(400., 1000.),
                    inverse_scale_factor: 1.,
                    ..default()
                },
                UiGlobalTransform::from_translation(Vec2::new(200., 100.)),
                bevy::ui::ComputedStackIndex(1),
            ))
            .id();
        let target = app
            .world_mut()
            .spawn((
                Button,
                Action::Options,
                Interaction::None,
                ComputedNode {
                    size: Vec2::new(100., 48.),
                    inverse_scale_factor: 1.,
                    ..default()
                },
                UiGlobalTransform::from_translation(Vec2::new(50., 24.)),
                bevy::ui::ComputedStackIndex(2),
                ChildOf(panel),
            ))
            .id();
        let send = |app: &mut App, phase, point| {
            app.world_mut().write_message(TouchInput {
                phase,
                position: point,
                window,
                id: 1,
                force: None,
            });
            app.update();
        };
        app.world_mut()
            .entity_mut(target)
            .insert(Interaction::Pressed);
        send(&mut app, TouchPhase::Started, Vec2::new(50., 24.));
        assert_eq!(
            *app.world().get::<Interaction>(target).unwrap(),
            Interaction::None
        );
        send(&mut app, TouchPhase::Moved, Vec2::new(50., 4.));
        assert_eq!(app.world().get::<ScrollPosition>(panel).unwrap().y, 20.);
        send(&mut app, TouchPhase::Ended, Vec2::new(50., 4.));
        assert_eq!(
            *app.world().get::<Interaction>(target).unwrap(),
            Interaction::None
        );
        app.world_mut()
            .entity_mut(target)
            .insert(Interaction::Pressed);
        send(&mut app, TouchPhase::Started, Vec2::new(50., 24.));
        send(&mut app, TouchPhase::Ended, Vec2::new(50., 24.));
        assert_eq!(
            *app.world().get::<Interaction>(target).unwrap(),
            Interaction::Pressed
        );
    }
}

#[cfg(test)]
mod isolation_tests {
    use super::*;

    #[test]
    fn desktop_configuration_needs_no_mobile_state_or_input_resources() {
        let mut app = App::new();
        configure(&mut app, false);
        assert!(!app.world().contains_resource::<ScrollMemory>());
        // Any mobile input/layout system would require resources absent here.
        app.update();
    }
}
