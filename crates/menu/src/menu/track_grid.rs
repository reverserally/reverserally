//! The scrolling track grid: folder filter, search and the lines drawn from
//! them. Scrolling moves whole lines, so no cell is ever cut in half.
use super::*;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::ui::RelativeCursorPosition;

pub const COLUMNS: usize = 4;
const ROW: f32 = 27.;
const CELL: f32 = 25.;
const HEADING: f32 = 22.;
const SCROLLBAR: f32 = 8.;
/// Whole lines one wheel notch moves.
const WHEEL_LINES: f32 = 3.;
const HOVER: Color = Color::srgb_u8(190, 210, 224);
/// A selected track that cannot start with the current roster or mode.
const INVALID_FILL: Color = Color::srgb_u8(118, 138, 152);
pub const FOLDER_ROW: f32 = 31.;

#[derive(Default)]
pub struct State {
    /// Folders shown, by name; empty shows every folder.
    pub folders: Vec<String>,
    pub query: String,
    /// The search box receives typed text.
    pub typing: bool,
    /// The caret, in characters from the start of the search.
    pub cursor: usize,
    /// The whole search is selected, so typing replaces it.
    pub selected: bool,
    /// The first line drawn.
    pub scroll: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// A folder heading and how many of its tracks are listed.
    Folder(String, usize),
    Tracks(Vec<usize>),
}

impl Line {
    fn height(&self) -> f32 {
        match self {
            Line::Folder(..) => HEADING,
            Line::Tracks(_) => ROW,
        }
    }
}

/// Where each screen draws its grid.
pub const SETUP: [f32; 4] = [35., 310., 590., 395.];
pub const SELECTION: [f32; 4] = [131., 456., 794., 195.];

/// Race setup's grid; season setup has no race format above it, so its
/// grid starts higher and runs taller.
pub fn setup_area(menu: &Menu) -> [f32; 4] {
    let [x, y, width, height] = SETUP;
    let shift = setup::track_shift(menu);
    [x, y - shift, width, height + shift]
}

fn height(menu: &Menu) -> f32 {
    if setup::integrated(menu) {
        setup_area(menu)[3]
    } else {
        SELECTION[3]
    }
}

pub fn lines(menu: &Menu) -> Vec<Line> {
    let catalog = &menu.catalog.tracks;
    let tracks = menu.tracks();
    let mut lines = Vec::new();
    for folder in tracks.chunk_by(|&a, &b| catalog[a].group == catalog[b].group) {
        lines.push(Line::Folder(catalog[folder[0]].group.clone(), folder.len()));
        lines.extend(folder.chunks(COLUMNS).map(|row| Line::Tracks(row.to_vec())));
    }
    lines
}

/// How many lines from `first` fit in `height`.
fn fitting(lines: &[Line], first: usize, height: f32) -> usize {
    let mut used = 0.;
    lines[first.min(lines.len())..]
        .iter()
        .take_while(|line| {
            used += line.height();
            used <= height
        })
        .count()
}

/// The first line that still fills the area to the end of the list.
fn last_scroll(lines: &[Line], height: f32) -> usize {
    let mut used = 0.;
    let mut first = lines.len();
    while first > 0 && used + lines[first - 1].height() <= height {
        used += lines[first - 1].height();
        first -= 1;
    }
    first
}

fn position(lines: &[Line], track: usize) -> Option<(usize, usize)> {
    lines.iter().enumerate().find_map(|(line, l)| match l {
        Line::Tracks(row) => row.iter().position(|&t| t == track).map(|c| (line, c)),
        Line::Folder(..) => None,
    })
}

/// Scroll the least that draws `track`, with its folder heading when it is in
/// the folder's first row.
pub fn reveal(menu: &mut Menu, track: usize) {
    let lines = lines(menu);
    let height = height(menu);
    let Some((line, _)) = position(&lines, track) else {
        return;
    };
    let top = if line > 0 && matches!(lines[line - 1], Line::Folder(..)) {
        line - 1
    } else {
        line
    };
    let scroll = &mut menu.track_list.scroll;
    if top < *scroll {
        *scroll = top;
    } else {
        while *scroll < line && *scroll + fitting(&lines, *scroll, height) <= line {
            *scroll += 1;
        }
    }
    *scroll = (*scroll).min(last_scroll(&lines, height));
}

pub fn scroll_by(menu: &mut Menu, delta: i32) {
    let last = last_scroll(&lines(menu), height(menu)) as i64;
    let scroll = menu.track_list.scroll as i64 + i64::from(delta);
    menu.track_list.scroll = scroll.clamp(0, last) as usize;
    menu.dirty = true;
}

fn focus(menu: &mut Menu, track: usize) {
    menu.select_track(Some(track));
    menu.focus = MenuFocus::Tracks;
    reveal(menu, track);
    menu.dirty = true;
}

/// Arrow keys move within a row and between rows, keeping the column where
/// the next row has one; they skip folder headings and stop at the ends.
pub fn move_focus(menu: &mut Menu, dx: i32, dy: i32) {
    let lines = lines(menu);
    let Some((line, column)) = menu.track.and_then(|t| position(&lines, t)) else {
        first_or_last(menu, false);
        return;
    };
    let Line::Tracks(row) = &lines[line] else {
        return;
    };
    if dx != 0 {
        let next = column as i32 + dx;
        if (0..row.len() as i32).contains(&next) {
            focus(menu, row[next as usize]);
        }
        return;
    }
    let mut next = line as i32 + dy;
    while (0..lines.len() as i32).contains(&next) {
        if let Line::Tracks(row) = &lines[next as usize] {
            focus(menu, row[column.min(row.len() - 1)]);
            return;
        }
        next += dy;
    }
}

/// Page Up/Down scroll by one screen less one line and keep the focused
/// track at the same place on screen.
pub fn page(menu: &mut Menu, delta: i32) {
    let lines = lines(menu);
    let height = height(menu);
    let shown = fitting(&lines, menu.track_list.scroll, height).max(2);
    let step = (shown - 1) as i32 * delta;
    let before = menu.track_list.scroll;
    let last = last_scroll(&lines, height);
    let scroll = (before as i32 + step).clamp(0, last as i32) as usize;
    menu.track_list.scroll = scroll;
    menu.dirty = true;
    let Some((line, column)) = menu.track.and_then(|t| position(&lines, t)) else {
        return;
    };
    let target = if scroll == before {
        // Already at an end: move to the first or last row.
        if delta < 0 { 0 } else { lines.len() - 1 }
    } else {
        (line as i64 + scroll as i64 - before as i64).clamp(0, lines.len() as i64 - 1) as usize
    };
    // The nearest row of tracks to the target line.
    let row = (0..lines.len())
        .flat_map(|d| [target.checked_sub(d), target.checked_add(d)])
        .flatten()
        .filter(|&i| i < lines.len())
        .find_map(|i| match &lines[i] {
            Line::Tracks(row) => Some(row),
            Line::Folder(..) => None,
        });
    if let Some(row) = row {
        let track = row[column.min(row.len() - 1)];
        menu.select_track(Some(track));
        reveal(menu, track);
    }
}

pub fn first_or_last(menu: &mut Menu, last: bool) {
    let tracks = menu.tracks();
    if let Some(&track) = if last { tracks.last() } else { tracks.first() } {
        focus(menu, track);
    }
}

/// After the listed tracks change, keep the focused track where it is still
/// listed, else focus the first listed one.
pub fn refresh(menu: &mut Menu) {
    menu.track_list.scroll = 0;
    let tracks = menu.tracks();
    match menu.track.filter(|track| tracks.contains(track)) {
        Some(track) => reveal(menu, track),
        None => menu.select_track(tracks.first().copied()),
    }
    menu.dirty = true;
}

/// Focus the search box. Entering it selects the search so typing replaces
/// it; a second click while typing only clears the selection.
pub fn start_typing(menu: &mut Menu) {
    let list = &mut menu.track_list;
    if list.typing {
        list.selected = false;
    } else {
        list.typing = true;
        list.cursor = list.query.chars().count();
        list.selected = !list.query.is_empty();
    }
    if setup::integrated(menu) {
        menu.setup_component = setup::ComponentFocus::Track;
    }
    menu.focus = MenuFocus::Tracks;
    menu.dirty = true;
}

/// The clear button: empty the search and keep typing in the box. Touch
/// types in a dialog, so there it only empties the search.
pub fn clear_search(menu: &mut Menu) {
    let typing = !menu.android_app();
    let list = &mut menu.track_list;
    list.typing = typing;
    list.cursor = 0;
    list.selected = false;
    if !list.query.is_empty() {
        list.query.clear();
        refresh(menu);
    }
    if setup::integrated(menu) {
        menu.setup_component = setup::ComponentFocus::Track;
    }
    menu.focus = MenuFocus::Tracks;
    menu.dirty = true;
}

/// Leave the search box for the grid, keeping the search.
pub fn stop_typing(menu: &mut Menu) {
    menu.track_list.typing = false;
    let tracks = menu.tracks();
    if let Some(track) = menu
        .track
        .filter(|track| tracks.contains(track))
        .or_else(|| tracks.first().copied())
    {
        focus(menu, track);
    }
    menu.dirty = true;
}

/// The byte offset of character `index` in `text`, or its length.
fn byte_at(text: &str, index: usize) -> usize {
    text.char_indices()
        .nth(index)
        .map_or(text.len(), |(at, _)| at)
}

/// Text typed into the search box. Enter or Down returns to the grid; Escape
/// clears the search and returns. Left, Right, Home and End move the caret and
/// drop the selection; Ctrl+A selects the whole search again.
pub fn type_keys(menu: &mut Menu, keys: &ButtonInput<Key>, control: bool) {
    if keys.just_pressed(Key::Tab) {
        menu.track_list.typing = false;
        menu.dirty = true;
        return;
    }
    let list = &mut menu.track_list;
    let mut query = list.query.clone();
    let len = query.chars().count();
    let mut cursor = list.cursor.min(len);
    let mut selected = list.selected;
    if keys.just_pressed(Key::Escape)
        || (control && keys.just_pressed(Key::Backspace))
        || (selected && keys.any_just_pressed([Key::Backspace, Key::Delete]))
    {
        query.clear();
    } else if keys.just_pressed(Key::Backspace) {
        if cursor > 0 {
            cursor -= 1;
            query.remove(byte_at(&query, cursor));
        }
    } else if keys.just_pressed(Key::Delete) {
        if cursor < len {
            query.remove(byte_at(&query, cursor));
        }
    } else if keys.any_just_pressed([Key::ArrowLeft, Key::ArrowRight, Key::Home, Key::End]) {
        // With the search selected, Left and Right go to its start and end.
        cursor = if keys.just_pressed(Key::Home) || (selected && keys.just_pressed(Key::ArrowLeft))
        {
            0
        } else if keys.just_pressed(Key::End) || selected {
            len
        } else if keys.just_pressed(Key::ArrowLeft) {
            cursor.saturating_sub(1)
        } else {
            (cursor + 1).min(len)
        };
        selected = false;
    } else if control {
        if reverserally_core::input::key_just_pressed(keys, "KeyA") {
            cursor = len;
            selected = true;
        }
    } else {
        let typed: String = keys
            .get_just_pressed()
            .filter_map(|key| match key {
                Key::Character(text) => Some(text.as_str()),
                Key::Space => Some(" "),
                _ => None,
            })
            .flat_map(str::chars)
            .filter(|c| !c.is_control())
            .collect();
        if !typed.is_empty() && selected {
            query.clear();
            cursor = 0;
            selected = false;
        }
        for c in typed.chars() {
            if query.chars().count() < 64 {
                query.insert(byte_at(&query, cursor), c);
                cursor += 1;
            }
        }
    }
    let list = &mut menu.track_list;
    list.cursor = cursor.min(query.chars().count());
    list.selected = selected && !query.is_empty();
    if query != list.query {
        list.query = query;
        refresh(menu);
    }
    menu.dirty = true;
    // Enter and Down keep typing while no track is listed to go to.
    if keys.just_pressed(Key::Escape)
        || (keys.any_just_pressed([Key::Enter, Key::ArrowDown]) && !menu.tracks().is_empty())
    {
        stop_typing(menu);
    }
}

/// The folder list's rows: All folders, then each folder.
pub fn folder_rows(menu: &Menu) -> usize {
    menu.groups.len() + 1
}

pub fn folder_label(menu: &Menu) -> String {
    match menu.track_list.folders.as_slice() {
        [] => "All folders".into(),
        [folder] => folder.clone(),
        folders => format!("{} folders", folders.len()),
    }
}

/// Show only the folder at list row `row`, or every folder for row 0.
pub fn select_folder(menu: &mut Menu, row: usize) {
    menu.track_list.folders = match row.checked_sub(1).and_then(|i| menu.groups.get(i)) {
        Some(group) => vec![group.clone()],
        None => Vec::new(),
    };
    refresh(menu);
}

/// Add the folder at list row `row` to the shown folders, or remove it when it
/// is shown already. Row 0 shows every folder.
pub fn add_folder(menu: &mut Menu, row: usize) {
    let Some(group) = row.checked_sub(1).and_then(|i| menu.groups.get(i)).cloned() else {
        menu.track_list.folders.clear();
        refresh(menu);
        return;
    };
    let folders = &mut menu.track_list.folders;
    if let Some(at) = folders.iter().position(|f| *f == group) {
        folders.remove(at);
    } else {
        folders.push(group);
        folders.sort_by_key(|f| menu.groups.iter().position(|g| g == f));
    }
    refresh(menu);
}

/// The previous or next single folder, passing through All folders.
pub fn step_folder(menu: &mut Menu, delta: i32) {
    let rows = folder_rows(menu) as i32;
    let current = match menu.track_list.folders.as_slice() {
        [folder] => menu
            .groups
            .iter()
            .position(|g| g == folder)
            .map_or(0, |i| i + 1),
        _ => 0,
    } as i32;
    select_folder(menu, (current + delta).rem_euclid(rows) as usize);
}

pub fn folder_shown(menu: &Menu, row: usize) -> bool {
    match row.checked_sub(1).and_then(|i| menu.groups.get(i)) {
        Some(group) => menu.track_list.folders.contains(group),
        None => menu.track_list.folders.is_empty(),
    }
}

/// The name drawn for folder list row `row`.
pub fn folder_name(menu: &Menu, row: usize) -> &str {
    row.checked_sub(1)
        .and_then(|i| menu.groups.get(i))
        .map_or("All folders", String::as_str)
}

/// "1 track" or "N tracks".
pub fn tracks_label(count: usize) -> String {
    if count == 1 {
        "1 track".into()
    } else {
        format!("{count} tracks")
    }
}

/// How many tracks the folder at list row `row` holds, or every track.
pub fn folder_track_count(menu: &Menu, row: usize) -> usize {
    match row.checked_sub(1).and_then(|i| menu.groups.get(i)) {
        Some(group) => menu
            .catalog
            .tracks
            .iter()
            .filter(|t| t.group == *group)
            .count(),
        None => menu.catalog.tracks.len(),
    }
}

/// The folder list rows the folder search keeps, in list order. Without a
/// search every row is kept; with one, the folders whose name contains it,
/// ignoring case, and never All folders.
pub fn folder_matches(menu: &Menu) -> Vec<usize> {
    let query = menu.modals.folder_query.to_lowercase();
    if query.is_empty() {
        return (0..folder_rows(menu)).collect();
    }
    (1..folder_rows(menu))
        .filter(|&row| folder_name(menu, row).to_lowercase().contains(&query))
        .collect()
}

/// Android's text dialog closed on the track search: apply its text, or keep
/// the search when it was cancelled.
#[cfg(feature = "android-spike")]
pub fn finish_touch_search(menu: &mut Menu, value: Option<String>) {
    menu.track_list.typing = false;
    if let Some(value) = value {
        let query: String = value
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(64)
            .collect();
        if query != menu.track_list.query {
            menu.track_list.query = query;
            menu.track_list.cursor = menu.track_list.query.chars().count();
            refresh(menu);
        }
    }
    menu.dirty = true;
}

/// Android's text dialog closed on the folder search.
#[cfg(feature = "android-spike")]
pub fn finish_touch_folder_search(menu: &mut Menu, value: Option<String>) {
    menu.modals.folder_typing = false;
    if let Some(value) = value {
        let query = value
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(64)
            .collect();
        set_folder_search(menu, query);
    }
    menu.dirty = true;
}

/// Replace the folder list's search.
pub fn set_folder_search(menu: &mut Menu, query: String) {
    if query != menu.modals.folder_query {
        menu.modals.folder_query = query;
        folder_search_changed(menu);
    }
    menu.dirty = true;
}

/// The folder search changed: keep the cursor on its row while that still
/// matches, otherwise move it to the first match.
fn folder_search_changed(menu: &mut Menu) {
    let matches = folder_matches(menu);
    if !matches.contains(&menu.modals.folder_cursor) {
        menu.modals.folder_cursor = matches.first().copied().unwrap_or(0);
    }
    menu.modals.folder_scroll = 0;
    reveal_folder(menu);
}

/// Typing in the open folder list edits its search. Backspace removes the
/// last character and Ctrl+Backspace the whole search. Space types only after
/// other text, since it otherwise selects the folder under the cursor.
pub fn type_folder_search(menu: &mut Menu, keys: &ButtonInput<Key>, control: bool) {
    let mut query = menu.modals.folder_query.clone();
    if keys.just_pressed(Key::Backspace) {
        if control {
            query.clear();
        } else {
            query.pop();
        }
    } else if !control {
        for key in keys.get_just_pressed() {
            let text = match key {
                Key::Character(text) => text.as_str(),
                Key::Space if !query.is_empty() => " ",
                _ => continue,
            };
            for c in text.chars().filter(|c| !c.is_control()) {
                if query.chars().count() < 64 {
                    query.push(c);
                }
            }
        }
    }
    if query != menu.modals.folder_query {
        menu.modals.folder_query = query;
        folder_search_changed(menu);
        menu.dirty = true;
    }
}

/// Move the folder list's cursor `delta` matching rows. `wrap` passes from
/// one end to the other; otherwise the cursor stops at the ends.
pub fn move_folder_cursor(menu: &mut Menu, delta: i32, wrap: bool) {
    let matches = folder_matches(menu);
    let Some(last) = matches.len().checked_sub(1) else {
        return;
    };
    let next = match matches.iter().position(|&r| r == menu.modals.folder_cursor) {
        None => 0,
        Some(at) if wrap => {
            (at as i64 + i64::from(delta)).rem_euclid(matches.len() as i64) as usize
        }
        Some(at) => (at as i64 + i64::from(delta)).clamp(0, last as i64) as usize,
    };
    menu.modals.folder_cursor = matches[next];
    reveal_folder(menu);
    menu.dirty = true;
}

/// Put the folder list's cursor on its first or last match.
pub fn folder_cursor_to_end(menu: &mut Menu, last: bool) {
    let matches = folder_matches(menu);
    let row = if last {
        matches.last()
    } else {
        matches.first()
    };
    if let Some(&row) = row {
        menu.modals.folder_cursor = row;
        reveal_folder(menu);
        menu.dirty = true;
    }
}

/// Keep the folder list's cursor row drawn.
pub fn reveal_folder(menu: &mut Menu) {
    let Some(cursor) = folder_matches(menu)
        .iter()
        .position(|&r| r == menu.modals.folder_cursor)
    else {
        return;
    };
    let scroll = &mut menu.modals.folder_scroll;
    if cursor < *scroll {
        *scroll = cursor;
    } else if cursor >= *scroll + FOLDER_ROWS {
        *scroll = cursor + 1 - FOLDER_ROWS;
    }
}

/// A region the mouse wheel and scrollbar move.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scroll {
    Tracks,
    Folders,
    /// Season setup's rounds.
    Calendar,
    /// The Seasons screen's list.
    Seasons,
}

pub fn scroll_area(commands: &mut Commands, parent: Entity, rect: [f32; 4], scroll: Scroll) {
    commands.spawn((
        scroll,
        RelativeCursorPosition::default(),
        bevy::ui::FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            left: px(rect[0]),
            top: px(rect[1]),
            width: px(rect[2]),
            height: px(rect[3]),
            ..default()
        },
        ChildOf(parent),
    ));
}

/// A thin bar showing which part of the list is drawn.
pub fn scrollbar(
    commands: &mut Commands,
    parent: Entity,
    rect: [f32; 4],
    first: f32,
    shown: f32,
    total: f32,
    scroll: Scroll,
) {
    if total <= shown {
        return;
    }
    let bar = commands
        .spawn((
            scroll,
            RelativeCursorPosition::default(),
            // Only the bar has an interaction; pressing or dragging on it jumps there.
            Interaction::default(),
            Node {
                position_type: PositionType::Absolute,
                left: px(rect[0]),
                top: px(rect[1]),
                width: px(rect[2]),
                height: px(rect[3]),
                ..default()
            },
            BackgroundColor(Color::srgb_u8(196, 212, 224)),
            ChildOf(parent),
        ))
        .id();
    let height = (rect[3] * shown / total).max(16.).min(rect[3]);
    let top = (rect[3] - height) * first / (total - shown).max(1.);
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(top),
            width: percent(100),
            height: px(height),
            ..default()
        },
        BackgroundColor(BLUE),
        bevy::ui::FocusPolicy::Pass,
        ChildOf(bar),
    ));
}

/// The mouse wheel scrolls the grid or folder list under the pointer by whole lines.
pub fn wheel(
    mut wheel: MessageReader<MouseWheel>,
    areas: Query<(&Scroll, &RelativeCursorPosition)>,
    preview: Res<reverserally_core::preview::State>,
    mut menu: ResMut<Menu>,
    mut remainder: Local<f32>,
) {
    let mut lines = 0.;
    for event in wheel.read() {
        lines -= match event.unit {
            MouseScrollUnit::Line => event.y * WHEEL_LINES,
            MouseScrollUnit::Pixel => event.y / ROW,
        };
    }
    let modals = &menu.modals;
    if lines == 0.
        || modals.car_dropdown
        || modals.driver_picker.is_some()
        || modals.profile_editor.is_some()
        || modals.driver_stats.is_some()
        || modals.info_page.is_some()
        || !modals.notices.is_empty()
        || modals.lan_open
        || modals.random_tracks.open
        || modals.options_open
        || modals.season_discard
        || preview.info.is_some()
    {
        return;
    }
    // An open folder list takes the wheel; otherwise the list under the pointer.
    let hovered = |target: Scroll| {
        areas
            .iter()
            .any(|(scroll, cursor)| *scroll == target && cursor.cursor_over())
    };
    let target = if menu.modals.folder_dropdown {
        Some(Scroll::Folders).filter(|&target| hovered(target))
    } else {
        [Scroll::Tracks, Scroll::Calendar, Scroll::Seasons]
            .into_iter()
            .find(|&target| hovered(target))
    };
    let Some(target) = target else {
        *remainder = 0.;
        return;
    };
    *remainder += lines;
    let whole = remainder.trunc();
    *remainder -= whole;
    if whole != 0. {
        match target {
            Scroll::Tracks => scroll_by(&mut menu, whole as i32),
            Scroll::Calendar => super::season_editor::scroll_by(&mut menu, whole as i32),
            Scroll::Seasons => super::season_editor::hub::scroll_by(&mut menu, whole as i32),
            Scroll::Folders => {
                let last = folder_matches(&menu).len().saturating_sub(FOLDER_ROWS) as i64;
                let scroll = menu.modals.folder_scroll as i64 + whole as i64;
                menu.modals.folder_scroll = scroll.clamp(0, last) as usize;
                menu.dirty = true;
            }
        }
    }
}

/// Pressing a scrollbar jumps there; dragging keeps following the pointer,
/// even beside the bar, until the button is released.
pub fn drag(
    bars: Query<(&Scroll, &RelativeCursorPosition, &Interaction)>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    mut menu: ResMut<Menu>,
    mut dragging: Local<Option<Scroll>>,
) {
    if !mouse.is_some_and(|mouse| mouse.pressed(MouseButton::Left)) {
        *dragging = None;
        return;
    }
    if dragging.is_none() {
        *dragging = bars
            .iter()
            .find(|(_, cursor, interaction)| {
                cursor.cursor_over() && **interaction == Interaction::Pressed
            })
            .map(|(bar, ..)| *bar);
    }
    let Some(scroll) = *dragging else {
        return;
    };
    let Some(position) = bars
        .iter()
        .find(|(bar, ..)| **bar == scroll)
        .and_then(|(_, cursor, _)| cursor.normalized)
    else {
        return;
    };
    // Bevy's normalized node coordinates are centered: -0.5..0.5 along the bar.
    let fraction = (position.y + 0.5).clamp(0., 1.);
    match scroll {
        Scroll::Tracks => {
            let lines = lines(&menu);
            let last = last_scroll(&lines, height(&menu));
            let next = (fraction * last as f32).round() as usize;
            if next != menu.track_list.scroll {
                menu.track_list.scroll = next;
                menu.dirty = true;
            }
        }
        Scroll::Folders => {
            let last = folder_matches(&menu).len().saturating_sub(FOLDER_ROWS);
            let next = (fraction * last as f32).round() as usize;
            if next != menu.modals.folder_scroll {
                menu.modals.folder_scroll = next;
                menu.dirty = true;
            }
        }
        Scroll::Calendar => super::season_editor::scroll_to(&mut menu, fraction),
        Scroll::Seasons => super::season_editor::hub::scroll_to(&mut menu, fraction),
    }
}

/// Pit crews matter only when a car can need service: fuel use, tyre wear or
/// damage is on, and the mode is not Hotlap, which turns them off.
pub fn needs_pit_crews(menu: &Menu) -> bool {
    if menu.hotlap && menu.race_length() == 0 {
        return false;
    }
    let consumables = setup::settings(menu).consumables;
    consumables.fuel_use > 0 || consumables.tyre_wear > 0 || consumables.damage_enabled()
}

pub fn fill(menu: &Menu, track: usize, hovered: bool) -> Color {
    let selected = menu.selected_tracks.contains(&track);
    if selected && menu.track_problem(track).is_some() {
        INVALID_FILL
    } else if selected {
        BLUE
    } else if hovered {
        HOVER
    } else {
        PAPER
    }
}

/// Draw the visible lines of the grid in `area`, outlining `focused`. Returns
/// each drawn cell's track, rect and entity.
pub fn draw(
    commands: &mut Commands,
    parent: Entity,
    menu: &Menu,
    area: [f32; 4],
    focused: Option<usize>,
) -> Vec<(usize, [f32; 4], Entity)> {
    let [x, y, width, height] = area;
    let lines = lines(menu);
    let first = menu.track_list.scroll.min(last_scroll(&lines, height));
    let shown = fitting(&lines, first, height);
    scroll_area(commands, parent, area, Scroll::Tracks);
    scrollbar(
        commands,
        parent,
        [x + width - SCROLLBAR, y, SCROLLBAR, height],
        first as f32,
        shown as f32,
        lines.len() as f32,
        Scroll::Tracks,
    );
    let pitch = (width - SCROLLBAR - 6.) / COLUMNS as f32;
    let crews = needs_pit_crews(menu);
    let mut cells = Vec::new();
    let mut top = y;
    for line in &lines[first..first + shown] {
        match line {
            Line::Folder(group, count) => {
                label(commands, parent, group, x + 2., top + 3., 13., BLUE);
                commands.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(x),
                        top: px(top + HEADING - 4.),
                        width: px(width - SCROLLBAR - 8.),
                        height: px(2),
                        ..default()
                    },
                    BackgroundColor(BLUE),
                    ChildOf(parent),
                ));
                // The count follows the name; folder names use a fixed-width font.
                let name_width = group.chars().count() as f32 * 7.9;
                label(
                    commands,
                    parent,
                    count.to_string(),
                    x + 12. + name_width,
                    top + 3.,
                    13.,
                    MUTED,
                );
            }
            Line::Tracks(row) => {
                for (column, &i) in row.iter().enumerate() {
                    let rect = [x + column as f32 * pitch, top, pitch - 4., CELL];
                    let entity = cell(commands, parent, menu, i, rect, focused == Some(i), crews);
                    cells.push((i, rect, entity));
                }
            }
        }
        top += line.height();
    }
    if lines.is_empty() {
        let text = if menu.track_list.query.trim().is_empty() {
            "No tracks in the shown folders."
        } else {
            "No tracks match the search."
        };
        label(commands, parent, text, x, y + 10., 17., INK);
    }
    cells
}

fn cell(
    commands: &mut Commands,
    parent: Entity,
    menu: &Menu,
    i: usize,
    rect: [f32; 4],
    focused: bool,
    crews: bool,
) -> Entity {
    let track = &menu.catalog.tracks[i];
    let no_crews = crews && !track.pit_crews;
    let selected = menu.selected_tracks.contains(&i);
    let invalid = menu.track_problem(i).is_some();
    let order = if menu.allows_series() {
        menu.selected_tracks
            .iter()
            .position(|&s| s == i)
            .map(|n| format!("{}. ", n + 1))
            .unwrap_or_default()
    } else {
        String::new()
    };
    let color = if selected {
        PAPER
    } else if invalid {
        MUTED
    } else {
        BLUE
    };
    let entity = button_colored(
        commands,
        parent,
        format!("{order}{}", track.name),
        rect,
        Some(Action::Track(i)),
        ButtonStyle {
            selected,
            outlined: focused,
            color,
        },
    );
    // Corner marks need room; otherwise the name takes the full width.
    let right = if track.gr2 || no_crews { 14. } else { 4. };
    commands
        .entity(entity)
        .insert(BackgroundColor(fill(menu, i, false)))
        .entry::<Node>()
        .and_modify(move |mut node| {
            node.justify_content = JustifyContent::FlexStart;
            node.padding = UiRect::new(px(5.), px(right), px(0.), px(0.));
        });
    // A small II in the bottom right corner marks GR2; GR1 is unmarked.
    if track.gr2 {
        commands.spawn((
            Text::new("II"),
            TextFont {
                font_size: FontSize::Px(10.),
                ..default()
            },
            TextColor(if selected { PAPER } else { MUTED }),
            Node {
                position_type: PositionType::Absolute,
                right: px(2),
                bottom: px(0),
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
            ChildOf(entity),
        ));
    }
    if no_crews {
        // A filled border triangle in the top right corner.
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(0),
                top: px(0),
                width: px(0),
                height: px(0),
                border: UiRect {
                    left: px(10.),
                    top: px(10.),
                    ..default()
                },
                ..default()
            },
            BorderColor {
                top: RED,
                ..BorderColor::all(Color::NONE)
            },
            bevy::ui::FocusPolicy::Pass,
            ChildOf(entity),
        ));
    }
    entity
}

/// Marks the search box so a click can place its caret.
#[derive(Component)]
pub struct SearchBox;

/// One character of the drawn search, by its index in the search.
#[derive(Component)]
pub struct SearchChar(pub usize);

/// The search box. It shows the search, a caret or selection while typing, or
/// a prompt, and a clear button while there is a search.
pub fn search_box(commands: &mut Commands, parent: Entity, menu: &Menu, rect: [f32; 4]) {
    let list = &menu.track_list;
    let typing = list.typing;
    let query = &list.query;
    // The clear button is square inside the border, with a small inset.
    let clear = rect[3] - 8.;
    let entity = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(rect[0]),
                top: px(rect[1]),
                width: px(rect[2]),
                height: px(rect[3]),
                padding: UiRect {
                    left: px(8.),
                    right: px(if query.is_empty() { 8. } else { clear + 4. }),
                    ..default()
                },
                align_items: AlignItems::Center,
                border: UiRect::all(px(2.)),
                overflow: Overflow::clip(),
                ..default()
            },
            BorderColor::all(if typing { BLUE } else { INK }),
            // The shared button hover repaints it, so it takes the button colour.
            BackgroundColor(PAPER),
            Button,
            Action::SearchTracks,
            SearchBox,
            ChildOf(parent),
        ))
        .id();
    let font = TextFont {
        font_size: FontSize::Px(17.),
        ..default()
    };
    if query.is_empty() && !typing {
        let prompt = if rect[2] > 200. {
            "Search all folders"
        } else {
            "Search"
        };
        commands.spawn((
            Text::new(prompt),
            TextLayout::no_wrap(),
            font,
            TextColor(MUTED),
            bevy::ui::FocusPolicy::Pass,
            ChildOf(entity),
        ));
        return;
    }
    let chars: Vec<char> = query.chars().collect();
    let selected = typing && list.selected && !chars.is_empty();
    let cursor = if typing {
        list.cursor.min(chars.len())
    } else {
        chars.len()
    };
    // Each character is its own span so a click can find the one under it.
    let part = |commands: &mut Commands, range: std::ops::Range<usize>| {
        // The highlight fills the text node; per-span backgrounds leave gaps.
        let text = commands
            .spawn((
                Text::default(),
                TextLayout::no_wrap(),
                font.clone(),
                BackgroundColor(if selected { BLUE } else { Color::NONE }),
                bevy::ui::FocusPolicy::Pass,
                ChildOf(entity),
            ))
            .id();
        for i in range {
            commands.spawn((
                TextSpan::new(chars[i].to_string()),
                font.clone(),
                TextColor(if selected { PAPER } else { INK }),
                SearchChar(i),
                ChildOf(text),
            ));
        }
    };
    part(commands, 0..cursor);
    if typing && !selected {
        commands.spawn((
            Node {
                width: px(2.),
                height: px(18.),
                flex_shrink: 0.,
                margin: UiRect::horizontal(px(1.)),
                ..default()
            },
            BackgroundColor(INK),
            bevy::ui::FocusPolicy::Pass,
            ChildOf(entity),
        ));
    }
    if cursor < chars.len() {
        part(commands, cursor..chars.len());
    }
    if !query.is_empty() {
        let button = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: px(2.),
                    top: px(2.),
                    width: px(clear),
                    height: px(clear),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(PAPER),
                Button,
                Action::ClearTrackSearch,
                ChildOf(entity),
            ))
            .id();
        commands.spawn((
            Text::new("×"),
            TextFont {
                font_size: FontSize::Px(clear),
                ..default()
            },
            TextColor(INK),
            bevy::ui::FocusPolicy::Pass,
            ChildOf(button),
        ));
    }
}

/// A click inside the search box while typing puts the caret between the
/// characters nearest the pointer. It runs before the button handler, whose
/// second click then only clears the selection.
pub fn place_caret(
    boxes: Query<&Interaction, (Changed<Interaction>, With<SearchBox>)>,
    texts: Query<(
        &bevy::text::ComputedTextBlock,
        &bevy::text::TextLayoutInfo,
        &ComputedNode,
        &bevy::ui::UiGlobalTransform,
    )>,
    chars: Query<&SearchChar>,
    window: Single<&Window>,
    mut menu: ResMut<Menu>,
) {
    if !menu.track_list.typing || !boxes.iter().any(|i| *i == Interaction::Pressed) {
        return;
    }
    let Some(pointer) = window.physical_cursor_position() else {
        return;
    };
    let mut centres = Vec::new();
    for (block, layout, node, transform) in &texts {
        let origin = node.content_box().min;
        for run in &layout.run_geometry {
            let Some(SearchChar(i)) = block
                .entities()
                .get(run.section_index)
                .and_then(|t| chars.get(t.entity).ok())
            else {
                continue;
            };
            let centre = transform.transform_point2(origin + run.bounds.center());
            centres.push((*i, centre.x));
        }
    }
    if centres.is_empty() {
        return;
    }
    let list = &mut menu.track_list;
    list.cursor = centres
        .iter()
        .filter(|(_, x)| *x > pointer.x)
        .map(|(i, _)| *i)
        .min()
        .unwrap_or(list.query.chars().count());
    list.selected = false;
    menu.dirty = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(groups: &[(&str, &str)]) -> Menu {
        let mut folders: Vec<String> = groups.iter().map(|(_, g)| (*g).to_owned()).collect();
        folders.sort();
        folders.dedup();
        let catalog: Catalog = serde_json::from_value(serde_json::json!({
            "cars": [], "warnings": [], "groups": folders,
            "tracks": groups
                .iter()
                .enumerate()
                .map(|(i, (name, group))| serde_json::json!({
                    "path": format!("{i}.trk"), "name": name, "group": group
                }))
                .collect::<Vec<_>>(),
        }))
        .unwrap();
        Menu {
            screen: setup::Screen::Race,
            groups: catalog.groups.clone(),
            catalog,
            ..default()
        }
    }

    #[test]
    fn lines_group_listed_tracks_by_folder_order_and_search_words() {
        // The catalog lists B's track first; folders still come in folder order.
        let mut menu = menu(&[
            ("Oak", "B"),
            ("Pine Ring", "A"),
            ("Birch", "A"),
            ("Ash", "A"),
            ("Elm", "A"),
            ("Yew", "A"),
        ]);
        assert_eq!(menu.tracks(), [1, 2, 3, 4, 5, 0]);
        assert_eq!(
            lines(&menu),
            [
                Line::Folder("A".into(), 5),
                Line::Tracks(vec![1, 2, 3, 4]),
                Line::Tracks(vec![5]),
                Line::Folder("B".into(), 1),
                Line::Tracks(vec![0]),
            ]
        );
        menu.track_list.query = "  RING   pine ".into();
        assert_eq!(menu.tracks(), [1]);
        // Folder names match too, and every word has to.
        menu.track_list.query = "b".into();
        assert_eq!(menu.tracks(), [2, 0]);
        menu.track_list.query = "b oak".into();
        assert_eq!(menu.tracks(), [0]);
        menu.track_list.query.clear();
        menu.track_list.folders = vec!["B".into()];
        assert_eq!(menu.tracks(), [0]);
        assert_eq!(folder_label(&menu), "B");
        // A search looks through every folder whatever the filter.
        menu.track_list.query = "pine".into();
        assert_eq!(menu.tracks(), [1]);
    }

    #[test]
    fn search_box_typing_edits_and_leaves() {
        let mut menu = menu(&[("Alpha", "A"), ("Beta", "A")]);
        menu.track = Some(1);
        start_typing(&mut menu);
        let mut keys = ButtonInput::<Key>::default();
        let mut send = |menu: &mut Menu, key: Key, control: bool| {
            keys.reset_all();
            keys.press(key);
            type_keys(menu, &keys, control);
        };
        send(&mut menu, Key::Character("a".into()), false);
        send(&mut menu, Key::Character("l".into()), false);
        assert_eq!(menu.track_list.query, "al");
        assert_eq!(menu.track, Some(0));
        send(&mut menu, Key::Character("x".into()), true);
        assert_eq!(menu.track_list.query, "al");
        send(&mut menu, Key::Backspace, true);
        assert_eq!(menu.track_list.query, "");
        for _ in 0..70 {
            send(&mut menu, Key::Character("e".into()), false);
        }
        assert_eq!(menu.track_list.query.chars().count(), 64);
        send(&mut menu, Key::Backspace, true);
        send(&mut menu, Key::Character("b".into()), false);
        send(&mut menu, Key::ArrowDown, false);
        assert!(!menu.track_list.typing);
        assert_eq!(menu.track_list.query, "b");
        assert_eq!(menu.track, Some(1));
    }
}
