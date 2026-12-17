//! Random menu choices use system randomness, independently of the race RNG.
use super::*;
use std::collections::HashSet;
pub mod touch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The tracks the grid lists: its shown folders and search.
    Shown,
    All,
}

/// Tracks that can start with this mode and roster.
pub fn candidates(menu: &Menu, scope: Scope) -> Vec<usize> {
    let tracks = match scope {
        Scope::Shown => menu.tracks(),
        Scope::All => (0..menu.catalog.tracks.len()).collect(),
    };
    tracks
        .into_iter()
        .filter(|&i| menu.track_problem(i).is_none())
        .collect()
}

pub fn sample(menu: &Menu, scope: Scope, count: usize) -> Result<Vec<usize>> {
    let mut tracks = candidates(menu, scope);
    ensure!(
        !tracks.is_empty(),
        "No supported tracks {}.",
        if scope == Scope::All {
            "in any folder"
        } else {
            "among the shown tracks"
        }
    );
    ensure!(
        (1..=1024).contains(&count),
        "Select between 1 and 1024 tracks."
    );
    ensure!(
        count <= tracks.len(),
        "Only {} supported tracks available. Choose a smaller track count.",
        tracks.len()
    );
    for i in 0..count {
        let next = i + random_index(tracks.len() - i).context("Cannot choose a random track")?;
        tracks.swap(i, next);
    }
    tracks.truncate(count);
    Ok(tracks)
}

/// Selected tracks a pick keeps: in a series or season, Shown tracks only
/// replaces just the tracks the grid lists, so tracks picked from other
/// folders stay. Every other pick replaces the whole selection.
fn kept(menu: &Menu, scope: Scope) -> HashSet<usize> {
    if scope == Scope::All || !menu.multi_track() {
        return HashSet::new();
    }
    let shown: HashSet<_> = menu.tracks().into_iter().collect();
    menu.selected_tracks
        .iter()
        .copied()
        .filter(|track| !shown.contains(track))
        .collect()
}

/// How many selected tracks or season rounds a pick keeps, repeats included.
fn kept_count(menu: &Menu, scope: Scope) -> usize {
    let kept = kept(menu, scope);
    menu.selected_tracks
        .iter()
        .filter(|track| kept.contains(track))
        .count()
}

impl Menu {
    pub fn random_tracks(&mut self, scope: Scope, count: usize) -> Result<()> {
        ensure!(
            count == 1 || self.multi_track(),
            "This mode supports one track only."
        );
        let kept = kept(self, scope);
        let keeps = |track: &usize| kept.contains(track);
        let room = 1024usize.saturating_sub(kept_count(self, scope));
        ensure!(
            count <= room,
            "A race series supports up to 1024 races. Choose at most {room} tracks."
        );
        let picks = sample(self, scope, count)?;
        let track = picks[0];
        if !self.tracks().contains(&track) {
            // A pick from every folder may be hidden; show every folder.
            self.track_list.folders.clear();
            self.track_list.query.clear();
        }
        self.select_track(Some(track));
        track_grid::reveal(self, track);
        // Kept tracks keep their order, and season rounds their rules; the
        // picks follow them, and new rounds follow All rounds.
        let rules = self
            .modals
            .season_defaults
            .unwrap_or_else(|| season_editor::defaults(self));
        if let Some(races) = &mut self.modals.season_races {
            races.retain(|race| keeps(&race.track));
            races.extend(picks.iter().map(|&track| season_editor::Race {
                track,
                rules,
                custom: false,
            }));
            self.modals.season_calendar.selected = None;
            season_editor::ensure_draft(self);
        }
        self.selected_tracks.retain(keeps);
        self.selected_tracks.extend(picks);
        self.update_track_status();
        self.setup_component = setup::ComponentFocus::Track;
        self.dirty = true;
        Ok(())
    }
}

pub struct State {
    pub open: bool,
    pub closed_by_key: bool,
    count: usize,
    folder_only: bool,
    cursor: usize,
    replace_count: bool,
    notice: String,
    /// Touch types the count in Android's text dialog.
    typing: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: false,
            closed_by_key: false,
            count: 1,
            folder_only: true,
            cursor: 0,
            replace_count: true,
            notice: String::new(),
            typing: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Edit {
    Count(i32),
    FocusCount,
    /// Touch: type the count in a text dialog.
    TypeCount,
    Folder,
    Choose,
    Cancel,
}

pub fn open(menu: &mut Menu) {
    let series = menu.multi_track();
    let state = &mut menu.modals.random_tracks;
    state.open = true;
    state.notice.clear();
    state.replace_count = true;
    state.typing = false;
    state.cursor = if series { 0 } else { 1 };
    if !series {
        state.count = 1;
    }
    menu.dirty = true;
}

pub fn act(menu: &mut Menu, edit: Edit) {
    if !menu.modals.random_tracks.open {
        return;
    }
    let series = menu.multi_track();
    menu.modals.random_tracks.notice.clear();
    match edit {
        Edit::Count(delta) if series => {
            let state = &mut menu.modals.random_tracks;
            state.count = (state.count as i32 + delta).clamp(1, 1024) as usize;
            state.cursor = 0;
            state.replace_count = true;
        }
        Edit::FocusCount if series => {
            menu.modals.random_tracks.cursor = 0;
            menu.modals.random_tracks.replace_count = true;
        }
        Edit::TypeCount if series => menu.modals.random_tracks.typing = true,
        Edit::Folder => {
            let state = &mut menu.modals.random_tracks;
            state.folder_only = !state.folder_only;
            state.cursor = 1;
        }
        Edit::Choose => {
            let state = &menu.modals.random_tracks;
            let scope = if state.folder_only {
                Scope::Shown
            } else {
                Scope::All
            };
            match menu.random_tracks(scope, state.count) {
                Ok(()) => menu.modals.random_tracks.open = false,
                Err(error) => menu.modals.random_tracks.notice = error.to_string(),
            }
        }
        Edit::Cancel => menu.modals.random_tracks.open = false,
        _ => (),
    }
    menu.dirty = true;
}

pub fn keyboard(menu: &mut Menu, keys: &ButtonInput<Key>, shift: bool) {
    let series = menu.multi_track();
    let state = &mut menu.modals.random_tracks;
    let edit = if keys.just_pressed(Key::Escape) {
        Some(Edit::Cancel)
    } else if keys.just_pressed(Key::Enter) {
        Some(if state.cursor == 3 {
            Edit::Cancel
        } else {
            Edit::Choose
        })
    } else if keys.just_pressed(Key::Tab)
        || keys.just_pressed(Key::ArrowUp)
        || keys.just_pressed(Key::ArrowDown)
    {
        let first = usize::from(!series);
        let backwards = (keys.just_pressed(Key::Tab) && shift) || keys.just_pressed(Key::ArrowUp);
        state.cursor =
            first + (state.cursor - first + if backwards { 3 - first } else { 1 }) % (4 - first);
        state.replace_count = true;
        None
    } else if state.cursor == 0
        && (keys.just_pressed(Key::ArrowLeft)
            || reverserally_core::input::key_just_pressed(keys, "Minus"))
    {
        Some(Edit::Count(-1))
    } else if state.cursor == 0
        && (keys.just_pressed(Key::ArrowRight)
            || reverserally_core::input::key_just_pressed(keys, "Equal"))
    {
        Some(Edit::Count(1))
    } else if reverserally_core::input::menu_select(keys) {
        Some(match state.cursor {
            0 => Edit::FocusCount,
            1 => Edit::Folder,
            2 => Edit::Choose,
            _ => Edit::Cancel,
        })
    } else {
        if series && state.cursor == 0 {
            if keys.just_pressed(Key::Backspace) {
                state.count /= 10;
                state.replace_count = false;
            }
            for key in keys.get_just_pressed() {
                if let Key::Character(text) = key {
                    for digit in text.chars().filter_map(|c| c.to_digit(10)) {
                        let next = if state.replace_count {
                            digit as usize
                        } else {
                            state.count * 10 + digit as usize
                        };
                        if next <= 999_999 {
                            state.count = next;
                            state.replace_count = false;
                        }
                    }
                }
            }
        }
        None
    };
    if let Some(edit) = edit {
        act(menu, edit);
    }
    if !menu.modals.random_tracks.open {
        menu.modals.random_tracks.closed_by_key = true;
    }
    menu.dirty = true;
}

/// What the Random dialog says under its choices.
pub struct Summary {
    pub available: usize,
    pub notice: String,
    /// The notice explains why the count cannot be chosen.
    pub problem: bool,
    pub can_choose: bool,
}

pub fn summary(menu: &Menu) -> Summary {
    let state = &menu.modals.random_tracks;
    let scope = if state.folder_only {
        Scope::Shown
    } else {
        Scope::All
    };
    let available = candidates(menu, scope).len();
    let kept = kept_count(menu, scope);
    let limit = available.min(1024usize.saturating_sub(kept));
    let can_choose = (1..=limit).contains(&state.count);
    let mut notice = if available == 0 {
        "No supported tracks available.".into()
    } else if !can_choose {
        format!("Choose a count between 1 and {limit}.")
    } else {
        state.notice.clone()
    };
    let problem = !notice.is_empty();
    if notice.is_empty() && !menu.multi_track() {
        notice = "This mode selects one track.".into();
    } else if notice.is_empty() && kept > 0 {
        notice = format!("Keeps {kept} selected from other folders.");
    }
    Summary {
        available,
        notice,
        problem,
        can_choose,
    }
}

pub fn draw(commands: &mut Commands, root: Entity, menu: &Menu) {
    let state = &menu.modals.random_tracks;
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
        Action::RandomTracks(Edit::Cancel),
        BackgroundColor(Color::NONE),
        ChildOf(overlay),
    ));
    let [x, y, width, height] = setup::track_random_rect(menu);
    // The button sits on race setup's wider canvas; this popup is drawn on the menu root.
    let x = x + setup::RACE_X;
    let panel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(x + width - 440.),
                top: px(y + height + 2.),
                width: px(440),
                height: px(265),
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
    let summary = summary(menu);
    let series = menu.multi_track();
    label(commands, panel, "Random tracks", 12., 8., 17., BLUE);
    label(commands, panel, "Track count", 12., 48., 18., INK);
    for (text, rect, edit) in [
        ("-".into(), [205., 38., 35., 34.], Edit::Count(-1)),
        (
            state.count.to_string(),
            [245., 38., 140., 34.],
            Edit::FocusCount,
        ),
        ("+".into(), [390., 38., 35., 34.], Edit::Count(1)),
    ] {
        button(
            commands,
            panel,
            text,
            rect,
            series.then_some(Action::RandomTracks(edit)),
            series && state.cursor == 0 && matches!(edit, Edit::FocusCount),
            true,
        );
    }
    button(
        commands,
        panel,
        "Shown tracks only",
        [12., 84., 413., 34.],
        Some(Action::RandomTracks(Edit::Folder)),
        state.folder_only,
        true,
    );
    if state.cursor == 1 {
        label(commands, panel, ">", 1., 93., 16., BLUE);
    }
    label(
        commands,
        panel,
        format!("{} available", track_grid::tracks_label(summary.available)),
        12.,
        129.,
        17.,
        INK,
    );
    let notice_color = if summary.problem { RED } else { MUTED };
    commands.spawn((
        Text::new(summary.notice),
        TextFont {
            font_size: FontSize::Px(16.),
            ..default()
        },
        TextColor(notice_color),
        Node {
            position_type: PositionType::Absolute,
            left: px(12),
            top: px(160),
            width: px(413),
            ..default()
        },
        ChildOf(panel),
    ));
    button(
        commands,
        panel,
        "Cancel",
        [12., 215., 135., 34.],
        Some(Action::RandomTracks(Edit::Cancel)),
        state.cursor == 3,
        true,
    );
    button(
        commands,
        panel,
        "Select random",
        [200., 215., 225., 34.],
        summary
            .can_choose
            .then_some(Action::RandomTracks(Edit::Choose)),
        state.cursor == 2,
        true,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu() -> Menu {
        Menu {
            screen: setup::Screen::Race,
            groups: vec!["First".into(), "Second".into(), "Empty".into()],
            catalog: Catalog {
                tracks: (0..50)
                    .map(|i| Entry {
                        lap_length: 0,
                        path: format!("track-{i}.trk").into(),
                        name: format!("Track {i}"),
                        group: if i < 49 { "First" } else { "Second" }.into(),
                        error: (i < 48).then(|| "Invalid track".into()),
                        index: 0,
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
                    .collect(),
                ..default()
            },
            selected_tracks: vec![0],
            laps: 5,
            ..default()
        }
    }

    #[test]
    fn random_series_replace_with_distinct_tracks_and_reject_oversized_requests_atomically() {
        for mode in [setup::Mode::Single, setup::Mode::Multiplayer] {
            let mut menu = menu();
            menu.setup_mode = mode;
            menu.selected_tracks = vec![49, 48];
            let original = menu.selected_tracks.clone();
            assert!(menu.random_tracks(Scope::All, 3).is_err());
            assert_eq!(menu.selected_tracks, original);
            menu.random_tracks(Scope::All, 2).unwrap();
            let mut sorted = menu.selected_tracks.clone();
            sorted.sort();
            assert_eq!(sorted, [48, 49]);
            assert_eq!(menu.track, Some(menu.selected_tracks[0]));
            let selected = menu.selected_tracks.clone();
            assert!(menu.random_tracks(Scope::All, 0).is_err());
            assert_eq!(menu.selected_tracks, selected);
        }
    }

    #[test]
    fn clear_empties_a_series_or_season_but_not_a_one_track_race() {
        let mut menu = menu();
        menu.selected_tracks = vec![48, 49];
        menu.clear_tracks();
        assert!(menu.selected_tracks.is_empty());
        menu.setup_mode = setup::Mode::Season;
        menu.selected_tracks = vec![48, 49, 48];
        season_editor::ensure_draft(&mut menu);
        menu.modals.season_calendar.selected = Some(2);
        menu.clear_tracks();
        assert!(menu.selected_tracks.is_empty());
        assert_eq!(menu.modals.season_races.as_deref().map(<[_]>::len), Some(0));
        assert_eq!(menu.modals.season_calendar.selected, None);
        let mut single = self::menu();
        single.laps = 0;
        single.clear_tracks();
        assert_eq!(single.selected_tracks, [0]);
    }

    #[test]
    fn random_dialog_keeps_count_scope_and_selection_separate_until_apply() {
        let mut menu = menu();
        menu.track_list.folders = vec!["First".into()];
        open(&mut menu);
        let mut keys = ButtonInput::default();
        keys.press(Key::Character("2".into()));
        keyboard(&mut menu, &keys, false);
        assert_eq!(menu.modals.random_tracks.count, 2);
        assert_eq!(menu.selected_tracks, [0]);
        act(&mut menu, Edit::Choose);
        assert!(menu.modals.random_tracks.open);
        assert!(menu.modals.random_tracks.notice.contains("Only 1"));
        assert_eq!(menu.selected_tracks, [0]);
        act(&mut menu, Edit::Folder);
        act(&mut menu, Edit::Choose);
        assert!(!menu.modals.random_tracks.open);
        assert_eq!(menu.selected_tracks.len(), 2);
        open(&mut menu);
        act(&mut menu, Edit::Count(1));
        let selected = menu.selected_tracks.clone();
        act(&mut menu, Edit::Cancel);
        assert_eq!(menu.selected_tracks, selected);
        open(&mut menu);
        keys.reset_all();
        keys.press(Key::Character("1025".into()));
        keyboard(&mut menu, &keys, false);
        assert_eq!(menu.modals.random_tracks.count, 1025);
        act(&mut menu, Edit::Choose);
        assert!(menu.modals.random_tracks.open);
        assert_eq!(menu.selected_tracks, selected);
        act(&mut menu, Edit::Cancel);
        menu.apply_race_edit(RaceEdit::Unrestricted(RaceDistance::Laps, false));
        assert_eq!(menu.selected_tracks.len(), 1);
        open(&mut menu);
        assert_eq!(menu.modals.random_tracks.count, 1);
        act(&mut menu, Edit::Count(20));
        assert_eq!(menu.modals.random_tracks.count, 1);
    }
}
