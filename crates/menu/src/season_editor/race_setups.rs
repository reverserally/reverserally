//! Race and season setup's Save and Load. A saved setup is a season
//! template: the roster with its cars, the rules and the tracks in order.
//! Race setup writes no per-round rules and loads only All rounds; season
//! setup keeps each round's own rules and the season name.
use super::*;

const PAGE: usize = 8;

struct Entry {
    path: PathBuf,
    /// None when the file cannot be read.
    name: Option<String>,
    title: String,
}

pub struct Dialog {
    saving: bool,
    name: String,
    pub typing: bool,
    entries: Vec<Entry>,
    page: usize,
    cursor: usize,
    /// The entry whose Delete waits for a second press.
    confirm_delete: Option<usize>,
    notice: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Open the list to save (true) or load.
    Open(bool),
    Name,
    Save,
    /// Load the entry, or take its name when saving.
    Choose(usize),
    Delete(usize),
    Page(i32),
    Close,
}

/// Offline races, series and seasons; multiplayer drivers are network
/// slots, not profiles.
pub fn available(menu: &Menu) -> bool {
    menu.screen == setup::Screen::Race
        && menu.setup_mode != setup::Mode::Multiplayer
        && menu.lobby.is_none()
}

fn season(menu: &Menu) -> bool {
    menu.setup_mode == setup::Mode::Season
}

fn entries(menu: &Menu) -> Result<Vec<Entry>> {
    Ok(template_files(&template_directory(menu)?)?
        .into_iter()
        .map(|path| match Template::read(&path) {
            Ok(template) => Entry {
                title: template_summary(&template),
                name: Some(template.name),
                path,
            },
            Err(_) => Entry {
                title: format!(
                    "{} (unavailable)",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ),
                name: None,
                path,
            },
        })
        .collect())
}

fn capture(menu: &Menu, name: &str) -> Result<Template> {
    if season(menu) {
        return capture_template(menu, name);
    }
    let args = menu
        .preferences
        .as_ref()
        .context("Race setup requires preferences")?;
    Template::new(
        name,
        defaults(menu),
        menu.selected_tracks
            .iter()
            .map(|&i| {
                Ok(reverserally_core::seasons::Race {
                    track: std::path::absolute(&menu.catalog.tracks[i].path)?,
                    rules: None,
                })
            })
            .collect::<Result<_>>()?,
        menu.roster.iter().map(|&i| &menu.drivers[i]),
        args,
        RaceSetup::capture(&args.preferences.game, menu.race_length() == 0, menu.hotlap),
    )
}

/// Replaces the race setup with the template's, or changes nothing on error.
/// The rules, roster profiles and track choice are saved as race setup edits.
fn load(menu: &mut Menu, path: &std::path::Path) -> Result<String> {
    let template = Template::read(path)?;
    if season(menu) {
        return load_season(menu, &template);
    }
    let (drivers, roster) = resolved_drivers(menu, &template)?;
    let mut tracks = Vec::new();
    for race in &template.races {
        let track = catalog_track(menu, &race.track)?;
        if !tracks.contains(&track) {
            tracks.push(track);
        }
    }
    let mut args = menu
        .preferences
        .clone()
        .context("Race setup requires preferences")?;
    SeasonRules::of_template(&template).apply_rules(&mut args);
    let rules = template.default_rules;
    apply_round_rules(&mut args, rules);
    let practice = template.race_setup.is_some_and(|setup| setup.practice);
    let hotlap = template.race_setup.is_some_and(|setup| setup.hotlap);
    let distance = rule_distance(rules);
    let length = if practice {
        0
    } else {
        rules
            .laps
            .max(rules.minutes.unwrap_or(0))
            .max(rules.kilometers.unwrap_or(0))
    };
    if let Some(file) = args.settings_file.clone() {
        let mut fields = rule_fields(&args)?;
        fields.extend([
            ("/game/race_distance", serde_json::json!(distance)),
            (
                match distance {
                    RaceDistance::Laps => "/game/race_laps",
                    RaceDistance::Minutes => "/game/race_minutes",
                    RaceDistance::Kilometers => "/game/race_kilometers",
                },
                serde_json::json!(length),
            ),
            ("/game/hotlap", serde_json::json!(hotlap)),
        ]);
        menu.queue_race_edit(file, fields);
    }
    for &i in &roster {
        menu.edit_driver(i, drivers[i].clone());
    }
    menu.preferences = Some(args);
    menu.distance = distance;
    match distance {
        RaceDistance::Laps => menu.laps = length,
        RaceDistance::Minutes => menu.minutes = length,
        RaceDistance::Kilometers => menu.kilometers = length,
    }
    menu.hotlap = hotlap;
    menu.roster = roster;
    menu.roster_row = 0;
    menu.selected_tracks = tracks;
    if !menu.allows_series() {
        menu.selected_tracks.truncate(1);
    }
    if let Some(&first) = menu.selected_tracks.first() {
        menu.select_track(Some(first));
        track_grid::reveal(menu, first);
    }
    menu.modals.race_setup_name.clone_from(&template.name);
    Ok(template.name)
}

/// Replaces the season draft with the template's calendar, rounds, roster
/// and rules, or changes nothing on error.
fn load_season(menu: &mut Menu, template: &Template) -> Result<String> {
    let (drivers, roster) = resolved_drivers(menu, template)?;
    let races = draft_races(menu, template.default_rules, &template.races)?;
    let drivers = roster.iter().map(|&i| (i, drivers[i].clone())).collect();
    install(
        menu,
        Setup {
            races,
            defaults: template.default_rules,
            roster,
            drivers,
            name: template.name.clone(),
            rules: SeasonRules::of_template(template),
        },
    )?;
    Ok(template.name.clone())
}

pub fn act(menu: &mut Menu, edit: Edit) {
    if let Edit::Open(saving) = edit {
        if !available(menu) {
            return;
        }
        let (entries, notice) = match entries(menu) {
            Ok(entries) => (entries, String::new()),
            Err(error) => (Vec::new(), format!("Cannot list saved setups: {error:#}")),
        };
        menu.modals.race_setups = Some(Dialog {
            saving,
            name: if season(menu) {
                menu.modals.season_name.trim().to_owned()
            } else if menu.modals.race_setup_name.is_empty() {
                "My setup".into()
            } else {
                menu.modals.race_setup_name.clone()
            },
            typing: saving,
            entries,
            page: 0,
            cursor: 0,
            confirm_delete: None,
            notice,
        });
        menu.dirty = true;
        return;
    }
    let Some(mut dialog) = menu.modals.race_setups.take() else {
        return;
    };
    if !matches!(edit, Edit::Name) {
        dialog.typing = false;
    }
    if !matches!(edit, Edit::Delete(_)) {
        dialog.confirm_delete = None;
    }
    let result = (|| -> Result<bool> {
        match edit {
            Edit::Open(_) => unreachable!(),
            Edit::Close => return Ok(false),
            Edit::Name => dialog.typing = dialog.saving,
            Edit::Page(delta) => {
                dialog.page = page(dialog.page, delta, dialog.entries.len(), PAGE);
                dialog.cursor = dialog.page * PAGE;
            }
            Edit::Save if dialog.saving => {
                let template = capture(menu, &dialog.name)?;
                let directory = template_directory(menu)?;
                menu.write_now(
                    move || Ok((publish_template(&directory, &template)?, template.name)),
                    |menu, result| match result {
                        Ok((replaced, name)) => {
                            if season(menu) {
                                menu.modals.season_name.clone_from(&name);
                            } else {
                                menu.modals.race_setup_name.clone_from(&name);
                            }
                            let listed = entries(menu);
                            if let Some(dialog) = &mut menu.modals.race_setups {
                                dialog.notice = saved_notice(&name, replaced);
                                if let Ok(entries) = listed {
                                    dialog.entries = entries;
                                }
                                dialog.cursor = dialog
                                    .entries
                                    .iter()
                                    .position(|e| e.name.as_deref() == Some(name.as_str()))
                                    .unwrap_or(0);
                                dialog.page = dialog.cursor / PAGE;
                            }
                        }
                        Err(error) => menu.save_failed("race setup", error),
                    },
                )?;
                dialog.notice = "Saving…".into();
            }
            Edit::Save => {}
            Edit::Choose(i) => {
                let entry = dialog.entries.get(i).context("Select a saved setup")?;
                dialog.cursor = i;
                dialog.page = i / PAGE;
                if dialog.saving {
                    if let Some(name) = &entry.name {
                        dialog.name.clone_from(name);
                    }
                } else {
                    let name = load(menu, &entry.path.clone())?;
                    menu.status = format!("Loaded '{name}'.");
                    return Ok(false);
                }
            }
            Edit::Delete(i) => {
                let entry = dialog.entries.get(i).context("Select a saved setup")?;
                if dialog.confirm_delete != Some(i) {
                    dialog.confirm_delete = Some(i);
                    return Ok(true);
                }
                let path = entry.path.clone();
                let name = entry.name.clone().unwrap_or_else(|| template_title(&path));
                dialog.confirm_delete = None;
                fs::remove_file(&path).with_context(|| format!("Delete {}", path.display()))?;
                dialog.entries = entries(menu)?;
                dialog.cursor = dialog.cursor.min(dialog.entries.len().saturating_sub(1));
                dialog.page = dialog.cursor / PAGE;
                dialog.notice = format!("Deleted '{name}'");
            }
        }
        Ok(true)
    })();
    match result {
        Ok(false) => {}
        Ok(true) => menu.modals.race_setups = Some(dialog),
        Err(error) => {
            dialog.notice = format!("{error:#}");
            menu.modals.race_setups = Some(dialog);
        }
    }
    menu.dirty = true;
}

pub fn keyboard(menu: &mut Menu, keys: &ButtonInput<Key>) {
    let dialog = menu.modals.race_setups.as_mut().unwrap();
    let pressed = keys.get_just_pressed().next().is_some();
    if dialog.typing {
        let mut save = false;
        for key in keys.get_just_pressed() {
            match key {
                Key::Escape | Key::ArrowDown | Key::Tab => dialog.typing = false,
                Key::Enter => save = true,
                Key::Backspace => {
                    dialog.name.pop();
                }
                Key::Character(text) => {
                    for c in text.chars().filter(|c| !c.is_control()) {
                        if dialog.name.chars().count() < 40 {
                            dialog.name.push(c);
                        }
                    }
                }
                Key::Space if dialog.name.chars().count() < 40 => dialog.name.push(' '),
                _ => {}
            }
        }
        if save {
            act(menu, Edit::Save);
        }
        menu.dirty |= pressed;
        return;
    }
    let len = dialog.entries.len();
    let edit = if keys.just_pressed(Key::Escape) {
        Some(Edit::Close)
    } else if let Some(delta) = reverserally_core::input::menu_page_delta(keys) {
        Some(Edit::Page(delta))
    } else if keys.just_pressed(Key::Delete) && len > 0 {
        Some(Edit::Delete(dialog.cursor))
    } else if keys.any_just_pressed([Key::Enter, Key::Space]) && len > 0 {
        Some(Edit::Choose(dialog.cursor))
    } else if dialog.saving && keys.just_pressed(Key::ArrowUp) && dialog.cursor == 0 {
        Some(Edit::Name)
    } else {
        None
    };
    if len > 0 && keys.any_just_pressed([Key::ArrowDown, Key::ArrowUp]) && edit.is_none() {
        let delta = if keys.just_pressed(Key::ArrowDown) {
            1
        } else {
            -1
        };
        dialog.cursor = (dialog.cursor as i32 + delta).rem_euclid(len as i32) as usize;
        dialog.page = dialog.cursor / PAGE;
        dialog.confirm_delete = None;
    }
    if let Some(edit) = edit {
        act(menu, edit);
    }
    menu.dirty |= pressed;
}

fn button_for(
    commands: &mut Commands,
    parent: Entity,
    text: impl Into<String>,
    rect: [f32; 4],
    edit: Edit,
    enabled: bool,
    selected: bool,
) {
    button(
        commands,
        parent,
        text,
        rect,
        enabled.then_some(Action::RaceSetups(edit)),
        selected,
        true,
    );
}

pub fn draw(commands: &mut Commands, root: Entity, menu: &Menu) {
    let dialog = menu.modals.race_setups.as_ref().unwrap();
    let overlay = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: px(1040.),
                height: px(770.),
                ..default()
            },
            GlobalZIndex(50),
            Interaction::default(),
            bevy::ui::FocusPolicy::Block,
            ChildOf(root),
        ))
        .id();
    let panel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(15.),
                top: px(15.),
                width: px(1010.),
                height: px(735.),
                border: UiRect::all(px(2.)),
                ..default()
            },
            BackgroundColor(PAPER),
            BorderColor::all(BLUE),
            ChildOf(overlay),
        ))
        .id();
    let (heading, explanation) = heading(dialog.saving, season(menu));
    label(commands, panel, heading, 20., 14., 25., RED);
    label(commands, panel, explanation, 20., 52., 14., INK);
    let top = if dialog.saving {
        label(commands, panel, "Name", 20., 97., 16., INK);
        button_for(
            commands,
            panel,
            format!("{}{}", dialog.name, if dialog.typing { "_" } else { "" }),
            [80., 88., 650., 38.],
            Edit::Name,
            true,
            dialog.typing,
        );
        button_for(
            commands,
            panel,
            "Save",
            [745., 88., 235., 38.],
            Edit::Save,
            !dialog.name.trim().is_empty(),
            false,
        );
        145.
    } else {
        90.
    };
    if dialog.entries.is_empty() {
        label(
            commands,
            panel,
            "No saved setups or season templates yet.",
            20.,
            top + 10.,
            18.,
            MUTED,
        );
    }
    for (i, entry) in dialog
        .entries
        .iter()
        .enumerate()
        .skip(dialog.page * PAGE)
        .take(PAGE)
    {
        let y = top + (i % PAGE) as f32 * 55.;
        let selected = !dialog.typing && dialog.cursor == i;
        button_for(
            commands,
            panel,
            entry.title.chars().take(80).collect::<String>(),
            [20., y, 830., 44.],
            Edit::Choose(i),
            !dialog.saving || entry.name.is_some(),
            selected,
        );
        button_for(
            commands,
            panel,
            delete_label(dialog.confirm_delete == Some(i)),
            [860., y, 120., 44.],
            Edit::Delete(i),
            true,
            false,
        );
    }
    button_for(
        commands,
        panel,
        "Previous",
        [20., 600., 120., 35.],
        Edit::Page(-1),
        dialog.page > 0,
        false,
    );
    button_for(
        commands,
        panel,
        "Next",
        [150., 600., 120., 35.],
        Edit::Page(1),
        (dialog.page + 1) * PAGE < dialog.entries.len(),
        false,
    );
    label(
        commands,
        panel,
        dialog.notice.chars().take(110).collect::<String>(),
        20.,
        655.,
        14.,
        RED,
    );
    button_for(
        commands,
        panel,
        "Close",
        [850., 675., 130., 38.],
        Edit::Close,
        true,
        false,
    );
}

#[cfg(feature = "android-spike")]
pub fn touch_text(menu: &Menu) -> Option<String> {
    menu.modals
        .race_setups
        .as_ref()
        .filter(|dialog| dialog.typing)
        .map(|dialog| dialog.name.clone())
}

#[cfg(feature = "android-spike")]
pub fn finish_touch_text(menu: &mut Menu, value: Option<String>) {
    if let Some(dialog) = &mut menu.modals.race_setups {
        if let Some(value) = value {
            dialog.name = value.chars().filter(|c| !c.is_control()).take(40).collect();
        }
        dialog.typing = false;
        menu.dirty = true;
    }
}

/// The dialog's title and what saving or loading keeps.
fn heading(saving: bool, season: bool) -> (&'static str, &'static str) {
    match (saving, season) {
        (true, false) => (
            "Save race setup",
            "Saves the drivers, their cars, the rules and the selected tracks. Saving under a listed name replaces it.",
        ),
        (false, false) => (
            "Load race setup",
            "Selects the saved tracks and drivers and restores their cars and the rules. Shared with season templates.",
        ),
        (true, true) => (
            "Save season setup",
            "Saves the rounds and their rules, drivers, cars and race rules. Saving under a listed name replaces it.",
        ),
        (false, true) => (
            "Load season setup",
            "Replaces the calendar, drivers and rules. Setups saved from race setup give every round the same rules.",
        ),
    }
}

pub fn draw_touch(ui: &mut reverserally_core::touch_ui::Ui, root: Entity, menu: &Menu) {
    use reverserally_core::touch_ui::{self as skin, Tone};
    let dialog = menu.modals.race_setups.as_ref().unwrap();
    let season = season(menu);
    let (heading, explanation) = heading(dialog.saving, season);
    let (body, footer) = ui.screen(root, heading, "", Some(Action::RaceSetups(Edit::Close)));
    crate::menu::touch::scroll(ui.commands, body, "race-setups");
    ui.note(body, explanation);
    if dialog.saving {
        let card = ui.card(body);
        ui.note(card, "NAME");
        ui.button(
            card,
            &dialog.name,
            Some(Action::RaceSetups(Edit::Name)),
            Tone::Secondary,
        );
    }
    for (i, entry) in dialog
        .entries
        .iter()
        .enumerate()
        .skip(dialog.page * PAGE)
        .take(PAGE)
    {
        let row = ui.row(body, 8.);
        // The summary after the name: its race and driver counts.
        let detail = match &entry.name {
            Some(name) => entry
                .title
                .strip_prefix(name.as_str())
                .unwrap_or(&entry.title)
                .split_whitespace()
                .collect::<Vec<_>>()
                .chunks(2)
                .map(|count| count.join(" "))
                .collect::<Vec<_>>()
                .join(" · "),
            None => "Cannot be read".into(),
        };
        let choice = ui.choice(
            row,
            entry.name.as_deref().unwrap_or(&entry.title),
            &detail,
            (!dialog.saving || entry.name.is_some()).then_some(Action::RaceSetups(Edit::Choose(i))),
            false,
        );
        ui.grow(choice);
        ui.button(
            row,
            delete_label(dialog.confirm_delete == Some(i)),
            Some(Action::RaceSetups(Edit::Delete(i))),
            Tone::Danger,
        );
    }
    if dialog.entries.is_empty() {
        ui.note(body, "No saved setups or season templates yet.");
    }
    ui.text(body, &dialog.notice, 17., skin::MUTED);
    ui.button(
        footer,
        "Previous",
        (dialog.page > 0).then_some(Action::RaceSetups(Edit::Page(-1))),
        Tone::Secondary,
    );
    ui.button(
        footer,
        "Next",
        ((dialog.page + 1) * PAGE < dialog.entries.len())
            .then_some(Action::RaceSetups(Edit::Page(1))),
        Tone::Secondary,
    );
    let spacer = ui.column(footer, 0.);
    ui.grow(spacer);
    if dialog.saving {
        ui.button(
            footer,
            "Save",
            (!dialog.name.trim().is_empty()).then_some(Action::RaceSetups(Edit::Save)),
            Tone::Primary,
        );
    } else {
        ui.button(
            footer,
            "Close",
            Some(Action::RaceSetups(Edit::Close)),
            Tone::Primary,
        );
    }
}

#[cfg(test)]
#[path = "race_setups_tests.rs"]
mod tests;
