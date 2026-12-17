//! Modal presentation and transient modal state.
use super::*;
use reverserally_core::preview::TimeText as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfoPage {
    Help,
    Credits,
}

/// Transient dialogs and drafts; never part of a native world or saved race.
#[derive(Default)]
pub struct State {
    pub notices: std::collections::VecDeque<Notice>,
    pub notice_closed_by_key: bool,
    pub lan_open: bool,
    pub search_at: Option<std::time::Instant>,
    pub lan_address: String,
    pub lan_replace_address: bool,
    pub info_page: Option<InfoPage>,
    pub info_closed_by_key: bool,
    pub car_driver: usize,
    pub car_dropdown: bool,
    pub car_picker_closed_by_key: bool,
    pub driver_picker: Option<driver_picker::State>,
    pub driver_picker_closed_by_key: bool,
    pub car_tier: bool,
    pub car_file: usize,
    pub car_overview_page: usize,
    pub car_overview_focus: bool,
    /// The picker's detail view: statistics, or the car's saved look.
    pub car_stats: bool,
    pub car_file_images: Vec<(u32, Option<Handle<Image>>)>,
    pub car_file_notice: String,
    pub car_preview_image: Option<Handle<Image>>,
    pub car_preview_notice: String,
    pub folder_dropdown: bool,
    pub folder_cursor: usize,
    /// The folder list's first drawn match.
    pub folder_scroll: usize,
    /// Typed text that filters the folder list; cleared whenever it opens.
    pub folder_query: String,
    /// Touch edits the folder search in Android's text dialog.
    pub folder_typing: bool,
    pub random_tracks: track_picker::State,
    pub driver_stats: Option<usize>,
    pub profile_editor: Option<profile_editor::Editor>,
    pub stats_reset_confirm: bool,
    pub stats_notice: String,
    pub options_open: bool,
    /// Return to Driving after creating the first human profile.
    pub resume_keybinds: bool,
    pub replay_files: Option<Vec<PathBuf>>,
    pub replay_page: usize,
    /// The Seasons screen's saved seasons.
    pub seasons: season_editor::hub::Hub,
    /// Season setup's Calendar tab.
    pub season_calendar: season_editor::Calendar,
    /// Season setup as it opened; leaving asks first once it differs.
    pub season_snapshot: Option<season_editor::Snapshot>,
    /// Leaving season setup waits for Discard or Keep editing.
    pub season_discard: bool,
    /// A list row to give keyboard focus once it is drawn.
    pub row_focus: Option<season_editor::RowFocus>,
    pub season_races: Option<Vec<season_editor::Race>>,
    pub season_defaults: Option<reverserally_core::seasons::RoundRules>,
    pub season_name: String,
    pub race_setups: Option<season_editor::race_setups::Dialog>,
    /// The race setup last saved or loaded, offered as the next save's name.
    pub race_setup_name: String,
}

pub struct Notice {
    pub title: String,
    pub message: String,
    pub pending: bool,
    /// Offers laps alone before the race instead of a plain OK.
    pub calibration: bool,
}

/// The offer's buttons, the suggested one first.
pub const CALIBRATION_CHOICES: [(&str, Action); 2] = [
    ("Drive laps", Action::CalibrationLaps),
    ("Start race", Action::Start),
];

#[derive(Component)]
pub struct NoticeScroll;

pub fn draw_notice(commands: &mut Commands, root: Entity, menu: &Menu) {
    let Some(notice) = menu.modals.notices.front() else {
        return;
    };
    let panel = modal_panel(commands, root);
    commands.entity(panel).insert(GlobalZIndex(50));
    let android = menu.android_app();
    label(
        commands,
        panel,
        &notice.title,
        28.,
        20.,
        if android { 34. } else { 25. },
        RED,
    );
    line(commands, panel, 28., 66., 748.);
    let content = commands
        .spawn((
            NoticeScroll,
            ScrollPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                left: px(28),
                top: px(90),
                width: px(748),
                height: px(if android { 360 } else { 420 }),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    commands.spawn((
        Text::new(&notice.message),
        TextFont {
            font_size: FontSize::Px(if android { 28. } else { 18. }),
            ..default()
        },
        TextLayout::linebreak(LineBreak::WordOrCharacter),
        TextColor(INK),
        Node {
            width: percent(100),
            flex_shrink: 0.,
            ..default()
        },
        ChildOf(content),
    ));
    if notice.calibration {
        for (i, (text, action)) in CALIBRATION_CHOICES.into_iter().enumerate() {
            let x = 775. - if android { 250. } else { 175. } * (2 - i) as f32;
            button(
                commands,
                panel,
                text,
                if android {
                    [x + 25., 480., 225., 110.]
                } else {
                    [x + 15., 550., 160., 36.]
                },
                Some(action),
                false,
                i == 0,
            );
        }
    } else if !notice.pending {
        button(
            commands,
            panel,
            "OK",
            if android {
                [550., 480., 225., 110.]
            } else {
                [665., 550., 110., 36.]
            },
            Some(Action::CloseNotice),
            false,
            false,
        );
    }
}

pub fn scroll_notice(
    menu: Res<Menu>,
    keys: Res<ButtonInput<Key>>,
    window: Single<&Window>,
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    mut scrolls: Query<(&mut ScrollPosition, &ComputedNode), With<NoticeScroll>>,
) {
    let mut delta = 0.;
    for event in wheel.read() {
        delta -= event.y
            * if event.unit == bevy::input::mouse::MouseScrollUnit::Line {
                48.
            } else {
                1.
            };
    }
    if menu.modals.notices.is_empty() || !window.focused {
        return;
    }
    if keys.pressed(Key::ArrowDown) {
        delta += 24.;
    }
    if keys.pressed(Key::ArrowUp) {
        delta -= 24.;
    }
    for (mut position, computed) in &mut scrolls {
        let max = ((computed.content_size().y - computed.size().y)
            * computed.inverse_scale_factor())
        .max(0.);
        position.y = (position.y + delta).clamp(0., max);
    }
}

pub fn folder_dropdown(commands: &mut Commands, root: Entity, menu: &Menu) {
    let overlay = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            GlobalZIndex(20),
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
        Action::DismissFolders,
        BackgroundColor(Color::NONE),
        ChildOf(overlay),
    ));
    let [x, y, _, height] = if setup::integrated(menu) {
        // The button sits on race setup's wider canvas; this list is drawn on the menu root.
        let [x, y, width, height] = setup::track_folder_rect(menu);
        [x + setup::RACE_X, y, width, height]
    } else {
        [164., 415., 340., 37.]
    };
    let width = 360.;
    let matches = track_grid::folder_matches(menu);
    let rows = matches.len();
    let list_height = FOLDER_ROWS as f32 * track_grid::FOLDER_ROW;
    let panel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(x),
                top: px(y + height + 2.),
                width: px(width),
                height: px(list_height + 84.),
                border: UiRect::all(px(2)),
                ..default()
            },
            GlobalZIndex(21),
            FocusBox,
            Interaction::default(),
            bevy::ui::FocusPolicy::Block,
            BorderColor::all(BLUE),
            BackgroundColor(PAPER),
            ChildOf(overlay),
        ))
        .id();
    label(commands, panel, "Track folders", 10., 8., 17., BLUE);
    if !menu.android_app() {
        folder_search(commands, panel, menu, [156., 4., width - 166., 28.]);
    }
    let first = menu
        .modals
        .folder_scroll
        .min(rows.saturating_sub(FOLDER_ROWS));
    track_grid::scroll_area(
        commands,
        panel,
        [0., 36., width, list_height],
        track_grid::Scroll::Folders,
    );
    if matches.is_empty() {
        label(commands, panel, "No folder matches", 12., 44., 17., MUTED);
    }
    for (line, &row) in matches.iter().enumerate().skip(first).take(FOLDER_ROWS) {
        let name = track_grid::folder_name(menu, row);
        let count = track_grid::folder_track_count(menu, row);
        let entity = button(
            commands,
            panel,
            format!("{name} ({count})"),
            [
                3.,
                36. + (line - first) as f32 * track_grid::FOLDER_ROW,
                width - 20.,
                track_grid::FOLDER_ROW - 1.,
            ],
            Some(Action::SelectFolder(row)),
            track_grid::folder_shown(menu, row),
            menu.modals.folder_cursor == row,
        );
        commands
            .entity(entity)
            .entry::<Node>()
            .and_modify(|mut node| node.justify_content = JustifyContent::FlexStart);
    }
    track_grid::scrollbar(
        commands,
        panel,
        [width - 14., 36., 8., list_height],
        first as f32,
        FOLDER_ROWS as f32,
        rows as f32,
        track_grid::Scroll::Folders,
    );
    button(
        commands,
        panel,
        "Close",
        [width - 95., list_height + 44., 86., 30.],
        Some(Action::CloseFolders),
        false,
        true,
    );
}

/// The folder list's search, typed into while the list is open. It shows the
/// search and a caret, or a prompt before anything is typed.
fn folder_search(commands: &mut Commands, parent: Entity, menu: &Menu, rect: [f32; 4]) {
    let query = &menu.modals.folder_query;
    let field = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(rect[0]),
                top: px(rect[1]),
                width: px(rect[2]),
                height: px(rect[3]),
                padding: UiRect::horizontal(px(8.)),
                align_items: AlignItems::Center,
                border: UiRect::all(px(2.)),
                overflow: Overflow::clip(),
                ..default()
            },
            BorderColor::all(BLUE),
            BackgroundColor(PAPER),
            ChildOf(parent),
        ))
        .id();
    let font = TextFont {
        font_size: FontSize::Px(17.),
        ..default()
    };
    if !query.is_empty() {
        commands.spawn((
            Text::new(query),
            TextLayout::no_wrap(),
            font.clone(),
            TextColor(INK),
            ChildOf(field),
        ));
    }
    commands.spawn((
        Node {
            width: px(2.),
            height: px(18.),
            flex_shrink: 0.,
            margin: UiRect::horizontal(px(1.)),
            ..default()
        },
        BackgroundColor(INK),
        ChildOf(field),
    ));
    if query.is_empty() {
        commands.spawn((
            Text::new("Type to search"),
            TextLayout::no_wrap(),
            font,
            TextColor(MUTED),
            ChildOf(field),
        ));
    }
}

/// The tinted layer behind a dialog. Clicking it can dismiss the dialog,
/// but hovering never repaints it as a button.
#[derive(Component)]
pub struct Backdrop;

/// Most dialogs fade the page behind them almost away.
const BACKDROP: Color = Color::srgba(0.86, 0.90, 0.93, 0.85);

pub fn modal_panel(commands: &mut Commands, root: Entity) -> Entity {
    modal_panel_inner(commands, root, None, BACKDROP)
}

pub fn dismissible_panel(commands: &mut Commands, root: Entity, dismiss: Action) -> Entity {
    modal_panel_inner(commands, root, Some(dismiss), BACKDROP)
}

/// A question about the page behind it, which stays readable.
pub fn confirmation_panel(commands: &mut Commands, root: Entity, dismiss: Action) -> Entity {
    modal_panel_inner(
        commands,
        root,
        Some(dismiss),
        Color::srgba(0.86, 0.90, 0.93, 0.45),
    )
}

fn modal_panel_inner(
    commands: &mut Commands,
    root: Entity,
    dismiss: Option<Action>,
    tint: Color,
) -> Entity {
    let overlay = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            GlobalZIndex(20),
            Interaction::default(),
            bevy::ui::FocusPolicy::Block,
            BackgroundColor(tint),
            Backdrop,
            ChildOf(root),
        ))
        .id();
    if let Some(action) = dismiss {
        commands.entity(overlay).insert((Button, action));
    }
    let panel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(115),
                top: px(90),
                width: px(810),
                height: px(610),
                border: UiRect::all(px(3)),
                ..default()
            },
            BorderColor::all(BLUE),
            BackgroundColor(PAPER),
            ChildOf(overlay),
        ))
        .id();
    if dismiss.is_some() {
        // Blank space inside the dialog must not count as an outside click.
        commands
            .entity(panel)
            .insert((Interaction::default(), bevy::ui::FocusPolicy::Block));
    }
    panel
}

pub fn shortcuts_modal(commands: &mut Commands, root: Entity) {
    let panel = modal_panel(commands, root);
    label(commands, panel, "Menu shortcuts", 28., 20., 25., RED);
    label(commands, panel, "Main menu", 28., 57., 18., BLUE);
    for (row, (keys, action)) in [
        (
            format!("{} (+ {})", String::from("Tab"), String::from("Shift")),
            "Next / previous setup section",
        ),
        (
            String::from("Up/Down (+ Shift)"),
            "Move focus / reorder race driver",
        ),
        (
            String::from("Left/Right (+ Shift)"),
            "Adjust or navigate / change AI skill/pace",
        ),
        (
            String::from("Space (+ Shift)"),
            "Select / only track or match cars",
        ),
        (
            String::from("+ / -"),
            "Change race length / focused AI skill/pace",
        ),
        (String::from("D"), "Cycle race distance units"),
        (String::from("PgUp/P / PgDn/N"), "Page through lists"),
        (
            String::from("I"),
            "Setting help, driver or track information",
        ),
        (String::from("F / Ctrl+F"), "Track folders / search tracks"),
        (String::from("R"), "Open random track selection"),
        (String::from("O"), "Open Settings"),
        (String::from("Enter"), "Start race"),
        (String::from("Esc"), "Back; ask to quit from main menu"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 83. + row as f32 * 20.;
        label(commands, panel, &keys, 28., y, 16., BLUE);
        label(commands, panel, action, 250., y, 16., INK);
    }
    label(commands, panel, "Settings", 28., 357., 18., BLUE);
    for (row, (keys, action)) in [
        (
            format!("{} (+ {})", String::from("Tab"), String::from("Shift")),
            "Next / previous setting",
        ),
        (
            String::from("PgUp/P / PgDn/N"),
            "Page through assets or keybinds",
        ),
        (
            format!("{} / {}", String::from("Up"), String::from("Down")),
            "Select a setting",
        ),
        (
            format!("{} / {}", String::from("Left"), String::from("Right")),
            "Adjust a setting or switch keybind groups",
        ),
        (String::from("Space"), "Edit the selected setting"),
        (
            String::from("Ctrl+S / Enter"),
            "Save settings / apply typed value",
        ),
        (
            String::from("Esc"),
            "Back, cancel text entry, or decline a prompt",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 383. + row as f32 * 22.;
        label(commands, panel, &keys, 28., y, 16., BLUE);
        label(commands, panel, action, 250., y, 16., INK);
    }
    label(
        commands,
        panel,
        format!(
            "Hover a race setting for help. {} or {} closes this page.",
            String::from("Space"),
            String::from("Esc")
        ),
        28.,
        557.,
        15.,
        BLUE,
    );
    button(
        commands,
        panel,
        "OK",
        [665., 550., 110., 36.],
        Some(Action::CloseInfo),
        false,
        false,
    );
}

pub fn driver_stats_modal(
    commands: &mut Commands,
    root: Entity,
    driver: &Driver,
    confirm: bool,
    notice: &str,
) {
    let panel = modal_panel(commands, root);
    commands.entity(panel).insert((DriverStatsModal, FocusBox));
    if confirm {
        label(
            commands,
            panel,
            "Reset driver statistics",
            40.,
            30.,
            24.,
            RED,
        );
        label(
            commands,
            panel,
            format!("Clear all statistics for {}?", driver.name),
            40.,
            130.,
            22.,
            INK,
        );
        label(
            commands,
            panel,
            "Name, car, colors and driving keys will be preserved.",
            40.,
            180.,
            18.,
            INK,
        );
        button(
            commands,
            panel,
            "Reset",
            [425., 540., 145., 38.],
            Some(Action::ConfirmStatsReset),
            false,
            true,
        );
        button(
            commands,
            panel,
            "Cancel",
            [595., 540., 145., 38.],
            Some(Action::CancelStatsReset),
            false,
            true,
        );
        return;
    }
    label(
        commands,
        panel,
        format!("Driver statistics - {}", driver.name),
        65.,
        23.,
        24.,
        RED,
    );
    line(commands, panel, 25., 70., 755.);
    for offset in [0., 340.] {
        label(commands, panel, "Place", 50. + offset, 110., 18., BLUE);
        label(commands, panel, "Seasons", 170. + offset, 110., 18., BLUE);
        label(commands, panel, "Races", 275. + offset, 110., 18., BLUE);
    }
    for place in 1..=MAX_DRIVERS {
        let offset = ((place - 1) / 12) as f32 * 340.;
        let y = 154. + ((place - 1) % 12) as f32 * 16.;
        let name = match place {
            1 => "Wins".into(),
            2 => "2nd places".into(),
            3 => "3rd places".into(),
            21 => "21st places".into(),
            22 => "22nd places".into(),
            23 => "23rd places".into(),
            _ => format!("{place}th places"),
        };
        label(commands, panel, name, 50. + offset, y, 15., BLUE);
        label(
            commands,
            panel,
            driver.statistics.season_finishes[place - 1].to_string(),
            215. + offset,
            y,
            15.,
            BLUE,
        );
        label(
            commands,
            panel,
            driver.statistics.finishes[place - 1].to_string(),
            310. + offset,
            y,
            15.,
            BLUE,
        );
    }
    line(commands, panel, 125., 350., 565.);
    label(commands, panel, "Total seasons", 50., 371., 22., BLUE);
    label(
        commands,
        panel,
        driver.statistics.seasons().to_string(),
        250.,
        371.,
        22.,
        BLUE,
    );
    label(commands, panel, "Total races", 390., 371., 22., BLUE);
    label(
        commands,
        panel,
        driver.statistics.races().to_string(),
        650.,
        371.,
        22.,
        BLUE,
    );
    for (name, value, y) in [
        ("Total points", driver.statistics.total_points, 419.),
        ("Fastest laps", driver.statistics.fastest_laps, 451.),
        ("Pole positions", driver.statistics.pole_positions, 483.),
    ] {
        label(commands, panel, name, 140., y, 22., BLUE);
        label(commands, panel, value.to_string(), 650., y, 22., BLUE);
    }
    label(
        commands,
        panel,
        notice.chars().take(90).collect::<String>(),
        40.,
        530.,
        15.,
        INK,
    );
    line(commands, panel, 25., 565., 755.);
    button(
        commands,
        panel,
        "Reset",
        [200., 572., 125., 32.],
        Some(Action::ResetDriverStats),
        false,
        false,
    );
    button(
        commands,
        panel,
        "OK",
        [525., 572., 125., 32.],
        Some(Action::CloseDriverStats),
        false,
        false,
    );
}

pub fn track_modal(commands: &mut Commands, root: Entity, info: &reverserally_core::preview::Info) {
    let panel = modal_panel(commands, root);
    label(
        commands,
        panel,
        format!("Track info - {}", info.name),
        35.,
        23.,
        24.,
        RED,
    );
    line(commands, panel, 25., 70., 755.);
    if let Some(image) = &info.image {
        commands.spawn((
            ImageNode::new(image.clone()),
            Node {
                position_type: PositionType::Absolute,
                left: px(25),
                top: px(97),
                width: px(315),
                height: px(315),
                ..default()
            },
            ChildOf(panel),
        ));
    } else {
        commands.spawn((
            Text::new(&info.status),
            TextFont {
                font_size: FontSize::Px(16.),
                ..default()
            },
            TextColor(INK),
            Node {
                position_type: PositionType::Absolute,
                left: px(35),
                top: px(170),
                width: px(315),
                ..default()
            },
            ChildOf(panel),
        ));
    }
    label(commands, panel, "Track length", 45., 435., 19., MUTED);
    label(
        commands,
        panel,
        info.lap_length_meters
            .map_or_else(|| "-".into(), |m| format!("{m} m")),
        45.,
        465.,
        20.,
        INK,
    );
    if !info.baseline.value.is_empty() {
        // With lap history choosing the baseline, the course's factor on the
        // player's base skill; the roster shows the base.
        let title = if info.baseline.adaptive {
            "Track factor"
        } else {
            "AI baseline"
        };
        label(commands, panel, title, 215., 435., 19., MUTED);
        label(
            commands,
            panel,
            info.baseline.value.clone(),
            215.,
            465.,
            20.,
            INK,
        );
        label(
            commands,
            panel,
            info.baseline.detail.clone(),
            215.,
            490.,
            12.,
            MUTED,
        );
    }
    label(commands, panel, "Author", 45., 504., 19., MUTED);
    commands.spawn((
        Text::new(if info.author.is_empty() {
            "-"
        } else {
            &info.author
        }),
        TextFont {
            font_size: FontSize::Px(20.),
            ..default()
        },
        TextColor(BLUE),
        Button,
        Action::OpenTrackDescription,
        BackgroundColor(PAPER),
        Node {
            position_type: PositionType::Absolute,
            left: px(45),
            top: px(532),
            width: px(335),
            min_height: px(28),
            ..default()
        },
        ChildOf(panel),
    ));
    label(commands, panel, "Track record", 425., 115., 21., MUTED);
    let record = info.track_record();
    if record.is_some()
        && let Some(image) = &info.record_car_image
    {
        commands.spawn((
            ImageNode::new(image.clone()),
            Name::new(if info.reverse {
                "Reverse record car"
            } else {
                "TRK record car"
            }),
            Node {
                position_type: PositionType::Absolute,
                left: px(345),
                top: px(140),
                width: px(72),
                height: px(72),
                ..default()
            },
            ChildOf(panel),
        ));
    }
    record_text(
        commands,
        panel,
        record.map_or_else(
            || {
                if info.record_notice == "Loading records..." {
                    "Loading records..."
                } else {
                    "No record yet"
                }
            },
            |r| r.driver.as_str(),
        ),
        record.map_or_else(String::new, |r| r.time_text()),
        155.,
        record.is_some(),
    );
    if let Some(record) = record {
        label(
            commands,
            panel,
            format!(
                "{} / {}",
                record.date.as_deref().unwrap_or("Date unknown"),
                record.car_name.as_deref().unwrap_or("Car unknown")
            ),
            425.,
            183.,
            14.,
            MUTED,
        );
    }
    label(commands, panel, "Best times", 425., 225., 21., MUTED);
    let times = info.best_times();
    for i in 0..6 {
        let time = times.get(i);
        record_text(
            commands,
            panel,
            time.map_or("-", |r| r.0.as_str()),
            time.map_or_else(|| "-".into(), |r| r.1.clone()),
            260. + i as f32 * 32.,
            time.is_some(),
        );
    }
    if info.reverse {
        label(commands, panel, "Reverse laps", 425., 502., 14., MUTED);
    }
    line(commands, panel, 25., 565., 755.);
    let trk_notice = if info.image.is_some() && !info.records.available {
        "Track records unavailable"
    } else {
        ""
    };
    let notice = [
        info.notice.as_str(),
        info.record_notice.as_str(),
        trk_notice,
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join("\n");
    if !notice.is_empty() {
        commands.spawn((
            Text::new(notice),
            TextFont {
                font_size: FontSize::Px(12.),
                ..default()
            },
            TextColor(INK),
            Node {
                position_type: PositionType::Absolute,
                left: px(425),
                top: px(523),
                width: px(350),
                height: px(39),
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(panel),
        ));
    }
    button(
        commands,
        panel,
        "Reset",
        [35., 572., 100., 32.],
        info.can_reset().then_some(Action::ResetRecords),
        false,
        false,
    );
    button(
        commands,
        panel,
        "OK",
        [665., 572., 100., 32.],
        (!info.resetting).then_some(Action::ClosePreview),
        false,
        false,
    );
    if info.baseline.adaptive {
        button(
            commands,
            panel,
            "Recalibrate AI",
            [370., 572., 185., 32.],
            info.can_recalibrate().then_some(Action::RecalibrateAi),
            false,
            false,
        );
    }
    let edit = Action::OpenEditor(super::editing::Target::Track);
    if super::capabilities::allows(false, edit) {
        button(
            commands,
            panel,
            "Edit",
            [565., 572., 90., 32.],
            (!info.resetting).then_some(edit),
            false,
            false,
        );
    }
}

#[derive(Component)]
pub struct DescriptionScroll;

fn track_description_modal(
    commands: &mut Commands,
    root: Entity,
    info: &reverserally_core::preview::Info,
) {
    let overlay = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            GlobalZIndex(30),
            Interaction::default(),
            bevy::ui::FocusPolicy::Block,
            BackgroundColor(Color::srgba(0.86, 0.90, 0.93, 0.85)),
            ChildOf(root),
        ))
        .id();
    let panel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(200),
                top: px(165),
                width: px(640),
                height: px(450),
                border: UiRect::all(px(3)),
                ..default()
            },
            BorderColor::all(BLUE),
            BackgroundColor(PAPER),
            ChildOf(overlay),
        ))
        .id();
    commands.spawn((
        Text::new(format!("Track description - {}", info.name)),
        TextFont {
            font_size: FontSize::Px(22.),
            ..default()
        },
        TextColor(RED),
        Node {
            position_type: PositionType::Absolute,
            left: px(25),
            top: px(20),
            width: px(584),
            ..default()
        },
        ChildOf(panel),
    ));
    line(commands, panel, 25., 72., 584.);
    let content = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(25),
                top: px(90),
                width: px(584),
                height: px(265),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            DescriptionScroll,
            ScrollPosition::default(),
            ChildOf(panel),
        ))
        .id();
    commands.spawn((
        Text::new(match info.description.as_deref() {
            None => "Description unavailable.".into(),
            Some(text) if text.trim().is_empty() => "No description provided.".into(),
            Some(text) => text.replace("\r\n", "\n").replace('\r', "\n"),
        }),
        TextFont {
            font_size: FontSize::Px(18.),
            ..default()
        },
        TextLayout::linebreak(LineBreak::WordOrCharacter),
        TextColor(INK),
        Node {
            width: percent(100),
            flex_shrink: 0.,
            ..default()
        },
        ChildOf(content),
    ));
    label(
        commands,
        panel,
        "Scroll: mouse wheel or Up / Down",
        25.,
        370.,
        14.,
        MUTED,
    );
    button(
        commands,
        panel,
        "OK",
        [255., 405., 125., 32.],
        Some(Action::CloseTrackDescription),
        false,
        false,
    );
}

pub fn scroll_description(
    menu: Res<Menu>,
    preview: Res<reverserally_core::preview::State>,
    keys: Res<ButtonInput<Key>>,
    window: Single<&Window>,
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    mut scrolls: Query<(&mut ScrollPosition, &ComputedNode), With<DescriptionScroll>>,
) {
    let mut delta = 0.;
    for event in wheel.read() {
        delta -= event.y
            * if event.unit == bevy::input::mouse::MouseScrollUnit::Line {
                24.
            } else {
                1.
            };
    }
    if !window.focused
        || !menu.modals.notices.is_empty()
        || !preview.info.as_ref().is_some_and(|i| i.description_open)
    {
        return;
    }
    if keys.pressed(Key::ArrowDown) {
        delta += 12.;
    }
    if keys.pressed(Key::ArrowUp) {
        delta -= 12.;
    }
    for (mut position, computed) in &mut scrolls {
        let max = ((computed.content_size().y - computed.size().y)
            * computed.inverse_scale_factor())
        .max(0.);
        position.y = (position.y + delta).clamp(0., max);
    }
}

fn record_text(
    commands: &mut Commands,
    panel: Entity,
    name: &str,
    time: String,
    y: f32,
    present: bool,
) {
    let color = if present { BLUE } else { MUTED };
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(425),
                top: px(y),
                width: px(240),
                height: px(32),
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(panel),
        ))
        .with_children(|p| {
            p.spawn((
                Text::new(name),
                TextFont {
                    font_size: FontSize::Px(22.),
                    ..default()
                },
                TextColor(color),
                TextLayout::no_wrap(),
            ));
        });
    commands.spawn((
        Text::new(time),
        TextFont {
            font_size: FontSize::Px(22.),
            ..default()
        },
        TextColor(color),
        TextLayout::justify(Justify::Right),
        Node {
            position_type: PositionType::Absolute,
            left: px(675),
            top: px(y),
            width: px(100),
            ..default()
        },
        ChildOf(panel),
    ));
}

pub fn draw_browser(commands: &mut Commands, root: Entity, menu: &Menu) -> bool {
    if let Some(files) = &menu.modals.replay_files {
        label(commands, root, "Replays", 35., 15., 25., RED);
        label(
            commands,
            root,
            "Saved races and practice sessions",
            35.,
            60.,
            18.,
            INK,
        );
        if files.is_empty() {
            label(
                commands,
                root,
                "No saved replays in the replays folder.",
                35.,
                120.,
                20.,
                INK,
            );
        }
        for (i, path) in files
            .iter()
            .enumerate()
            .skip(menu.modals.replay_page * 10)
            .take(10)
        {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let size = path.metadata().map_or(0, |m| m.len());
            button(
                commands,
                root,
                format!("{name}   ({:.2} MiB)", size as f64 / 1048576.),
                [35., 105. + (i % 10) as f32 * 52., 960., 44.],
                Some(Action::Replay(i)),
                false,
                false,
            );
        }
        button(
            commands,
            root,
            "Previous",
            [35., 655., 150., 38.],
            (menu.modals.replay_page > 0).then_some(Action::ReplayPage(-1)),
            false,
            false,
        );
        button(
            commands,
            root,
            "Next",
            [200., 655., 150., 38.],
            ((menu.modals.replay_page + 1) * 10 < files.len()).then_some(Action::ReplayPage(1)),
            false,
            false,
        );
        button(
            commands,
            root,
            "Back",
            [845., 725., 135., 38.],
            Some(Action::CloseReplays),
            false,
            false,
        );
        return true;
    }
    false
}

pub fn draw_overlays(
    commands: &mut Commands,
    root: Entity,
    menu: &Menu,
    preview: &reverserally_core::preview::State,
) {
    if menu.modals.lan_open {
        let panel = dismissible_panel(commands, root, Action::LanClose);
        commands.entity(panel).insert(Node {
            position_type: PositionType::Absolute,
            left: px(115),
            top: px(230),
            width: px(810),
            height: px(310),
            border: UiRect::all(px(3)),
            ..default()
        });
        label(commands, panel, "Join private race", 28., 20., 25., RED);
        label(commands, panel, "Invitation", 28., 75., 18., BLUE);
        let invitation = menu.modals.lan_address.chars().take(70).collect::<String>();
        button(
            commands,
            panel,
            if invitation.is_empty() {
                "Paste invitation".into()
            } else {
                format!("> {invitation}_")
            },
            [28., 110., 748., 48.],
            Some(Action::LanPaste),
            false,
            true,
        );
        label(
            commands,
            panel,
            menu.status.chars().take(75).collect::<String>(),
            28.,
            180.,
            16.,
            RED,
        );
        button(
            commands,
            panel,
            "Back",
            [28., 240., 160., 40.],
            Some(Action::LanClose),
            false,
            true,
        );
        button(
            commands,
            panel,
            "Join",
            [596., 240., 180., 40.],
            (!menu.modals.lan_address.trim().is_empty()).then_some(Action::LanJoin),
            false,
            true,
        );
        return;
    }
    if menu.modals.season_discard {
        use season_editor::Edit;
        let panel = confirmation_panel(commands, root, Action::EditSeason(Edit::KeepEditing));
        commands.entity(panel).insert(Node {
            position_type: PositionType::Absolute,
            left: px(195),
            top: px(260),
            width: px(650),
            height: px(220),
            border: UiRect::all(px(3)),
            ..default()
        });
        label(
            commands,
            panel,
            "Discard this season setup?",
            28.,
            20.,
            25.,
            RED,
        );
        for (row, line) in [
            "Leaving loses the calendar and its rules.",
            "Save keeps them as a setup to load later.",
        ]
        .into_iter()
        .enumerate()
        {
            label(commands, panel, line, 28., 75. + row as f32 * 28., 17., INK);
        }
        button(
            commands,
            panel,
            "Keep editing",
            [28., 150., 220., 40.],
            Some(Action::EditSeason(Edit::KeepEditing)),
            false,
            true,
        );
        button(
            commands,
            panel,
            "Discard",
            [416., 150., 200., 40.],
            Some(Action::EditSeason(Edit::Discard)),
            false,
            true,
        );
        return;
    }
    if let Some(page) = menu.modals.info_page {
        match page {
            InfoPage::Help => shortcuts_modal(commands, root),
            InfoPage::Credits => credits::draw(commands, root),
        }
        return;
    }
    if menu.modals.race_setups.is_some() {
        season_editor::race_setups::draw(commands, root, menu);
    }
    if menu.modals.car_dropdown {
        car_picker::dropdown(commands, root, menu);
    }
    if menu.modals.driver_picker.is_some()
        && menu.modals.profile_editor.is_none()
        && menu.modals.driver_stats.is_none()
    {
        driver_picker::draw(commands, root, menu);
    }
    if menu.modals.folder_dropdown {
        folder_dropdown(commands, root, menu);
    }
    if menu.modals.random_tracks.open {
        track_picker::draw(commands, root, menu);
    }
    if let Some(info) = &preview.info {
        track_modal(commands, root, info);
        if info.description_open {
            track_description_modal(commands, root, info);
        }
    }
    profile_editor::paint(commands, root, menu);
    if let Some(profile) = menu.modals.driver_stats {
        driver_stats_modal(
            commands,
            root,
            &menu.drivers[profile],
            menu.modals.stats_reset_confirm,
            &menu.modals.stats_notice,
        );
    }
}
