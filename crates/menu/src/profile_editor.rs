//! Draft-based profile management in the main menu.
use super::*;
#[path = "profile_editor/touch.rs"]
pub mod touch;
use bevy::input::touch::Touches;
use bevy::ui::RelativeCursorPosition;

#[derive(Component, Clone, Copy)]
pub struct ColorSlider(pub usize, pub usize);

#[derive(Component)]
pub struct Caret;

#[derive(Clone)]
pub struct Editor {
    pub draft: Driver,
    existing: bool,
    pub(crate) multiplayer: bool,
    pub typing: bool,
    field: Field,
    replace_name: bool,
    pub deleting: bool,
    pub capturing: Option<usize>,
    pub(crate) control_row: Option<usize>,
    pub status: String,
    pub preview_image: Option<Handle<Image>>,
    pub preview_notice: String,
}
/// The text field typing edits.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Name,
    ShortName,
    Folder,
}

impl Field {
    /// The longest text the field holds, in characters.
    pub fn limit(self) -> usize {
        match self {
            Self::Name => 40,
            Self::ShortName => 3,
            Self::Folder => profiles::FOLDER_CHARS,
        }
    }

    pub fn text(self, driver: &mut Driver) -> &mut String {
        match self {
            Self::Name => &mut driver.name,
            Self::ShortName => &mut driver.short_name,
            Self::Folder => &mut driver.folder,
        }
    }

    /// Whether the field accepts `c`. Short names hold no spaces.
    pub fn accepts(self, c: char) -> bool {
        !c.is_control() && (self != Self::ShortName || !c.is_whitespace())
    }
}

#[derive(Clone, Copy, Debug)]
pub enum EditAction {
    Color(usize, usize, i16),
    Paint(usize, [u8; 3]),
    /// Clear the helmet colour, so the helmet shows Color 2 again.
    ClearHelmet,
    Binding(usize),
    DefaultBindings,
    GamepadBindings,
    Name,
    ShortName,
    Folder,
    Controller,
    Skill(i16),
    Pace(i16),
    Consistency(i16),
    Aggression(i16),
    Car(i32),
    Save,
    Cancel,
    Delete,
    ConfirmDelete,
}

/// The paints the editor shows: Color 1, Color 2 and the helmet.
pub const PAINTS: usize = 3;
pub const HELMET: usize = 2;

/// Paint `color` as drawn. An unset helmet shows Color 2.
pub fn shown_paint(d: &Driver, color: usize) -> [u8; 3] {
    match color {
        0 => d.primary_color,
        1 => d.secondary_color,
        _ => d.helmet_color.unwrap_or(d.secondary_color),
    }
}

/// Paint `color` for editing. Editing an unset helmet gives it its own
/// colour, starting from Color 2.
fn paint_mut(d: &mut Driver, color: usize) -> &mut [u8; 3] {
    let secondary = d.secondary_color;
    match color {
        0 => &mut d.primary_color,
        1 => &mut d.secondary_color,
        _ => d.helmet_color.get_or_insert(secondary),
    }
}

pub fn open(menu: &mut Menu, profile: Option<usize>) {
    let existing = profile.is_some();
    let draft = profile
        .and_then(|i| menu.drivers.get(i).cloned())
        .unwrap_or_else(|| {
            let mut d = profiles::defaults().expect("valid profile seed").remove(0);
            d.id = profiles::new_id();
            d.recovery_binding = None;
            d.short_name = "DRV".into();
            let mut n = 1;
            loop {
                d.name = format!("Driver {n}");
                if !menu
                    .drivers
                    .iter()
                    .any(|p| p.name.eq_ignore_ascii_case(&d.name))
                {
                    break;
                }
                n += 1;
            }
            assign_default_car(
                std::slice::from_mut(&mut d),
                menu.catalog.cars.iter().find(|c| c.error.is_none()),
            );
            d
        });
    menu.modals.driver_stats = None;
    menu.modals.profile_editor = Some(Editor {
        draft,
        existing,
        multiplayer: false,
        typing: false,
        field: Field::Name,
        replace_name: false,
        deleting: false,
        capturing: None,
        control_row: None,
        status: String::new(),
        preview_image: None,
        preview_notice: "Loading car…".into(),
    });
    menu.dirty = true;
}

pub fn open_multiplayer(menu: &mut Menu) {
    let result = profiles::multiplayer::read(&menu.driver_settings);
    match result {
        Ok(profile) => {
            menu.multiplayer_profile = profile.clone();
            open(menu, None);
            let editor = menu.modals.profile_editor.as_mut().unwrap();
            editor.existing = profile.is_some();
            editor.multiplayer = true;
            editor.draft = profile.unwrap_or_else(profiles::multiplayer::draft);
            assign_default_car(
                std::slice::from_mut(&mut editor.draft),
                menu.catalog.cars.iter().find(|c| c.error.is_none()),
            );
        }
        Err(error) => {
            menu.multiplayer_profile = None;
            menu.report_error(format!("Cannot read multiplayer profile: {error:#}"));
        }
    }
}

pub fn enter_multiplayer(menu: &mut Menu) {
    match profiles::multiplayer::read(&menu.driver_settings) {
        Ok(Some(profile)) => menu.multiplayer_profile = Some(profile),
        Ok(None) => open_multiplayer(menu),
        Err(error) => {
            menu.multiplayer_profile = None;
            menu.report_error(format!("Cannot read multiplayer profile: {error:#}"));
        }
    }
}

pub fn act(menu: &mut Menu, action: EditAction) {
    if menu.saves.explicit.is_some() {
        return;
    }
    let Some(mut editor) = menu.modals.profile_editor.take() else {
        return;
    };
    if editor.capturing.is_some() && matches!(action, EditAction::Cancel) && !menu.android_app() {
        editor.capturing = None;
        editor.status.clear();
        menu.modals.profile_editor = Some(editor);
        menu.dirty = true;
        return;
    }
    editor.control_row = None;
    let result = (|| -> Result<bool> {
        match action {
            EditAction::Paint(color, rgb) => {
                ensure!(color < PAINTS, "Invalid paint slot");
                *paint_mut(&mut editor.draft, color) = rgb;
                editor.typing = false;
            }
            EditAction::Color(color, channel, delta) => {
                ensure!(color < PAINTS && channel < 3, "Invalid color channel");
                let rgb = paint_mut(&mut editor.draft, color);
                rgb[channel] = (i16::from(rgb[channel]) + delta).clamp(0, 255) as u8;
                editor.typing = false;
                editor.capturing = None;
            }
            EditAction::ClearHelmet => {
                editor.draft.helmet_color = None;
                editor.typing = false;
                editor.capturing = None;
            }
            EditAction::Binding(i) => {
                ensure!(
                    i < control_count(editor.multiplayer) && editor.draft.controller == "human",
                    "Invalid profile action"
                );
                editor.typing = false;
                editor.capturing = Some(i);
                editor.control_row = Some(i);
                editor.status.clear();
                if menu.android_app() {
                    editor.status = if i == 4 {
                        "Press a key or controller input. Backspace clears recovery; Escape cancels.".into()
                    } else {
                        "Press a key, controller button or stick direction. Escape cancels.".into()
                    };
                }
            }
            EditAction::DefaultBindings => {
                editor.draft.bindings = profiles::default_bindings();
                editor.draft.recovery_binding =
                    profiles::default_recovery_binding(&editor.draft.id);
                editor.capturing = None;
                editor.typing = false;
                editor.status.clear();
            }
            EditAction::GamepadBindings => {
                ensure!(editor.draft.controller == "human", "Invalid profile action");
                editor.capturing = Some(5);
                editor.typing = false;
                editor.status.clear();
                if menu.android_app() {
                    editor.status =
                        "Press a controller button to assign its Xbox layout. Escape cancels."
                            .into();
                }
            }
            EditAction::Cancel => {
                if editor.multiplayer {
                    menu.multiplayer_join = None;
                }
                return Ok(true);
            }
            EditAction::Name | EditAction::ShortName | EditAction::Folder => {
                editor.typing = true;
                editor.field = match action {
                    EditAction::Name => Field::Name,
                    EditAction::ShortName => Field::ShortName,
                    _ => Field::Folder,
                };
                editor.replace_name = true;
                editor.capturing = None;
            }
            EditAction::Controller => {
                ensure!(!editor.multiplayer, "Multiplayer profiles must be human");
                editor.typing = false;
                if editor.draft.controller == "human" {
                    editor.draft.controller = "ai".into();
                    editor.draft.skill = Some(100);
                } else {
                    editor.draft.controller = "human".into();
                    editor.draft.skill = None;
                }
            }
            EditAction::Skill(delta) => {
                if let Some(skill) = editor.draft.skill {
                    editor.draft.skill = Some((i16::from(skill) + delta).clamp(0, 200) as u8);
                }
                editor.typing = false;
            }
            EditAction::Consistency(delta) => {
                if editor.draft.skill.is_some() {
                    editor.draft.consistency =
                        (i16::from(editor.draft.consistency) + delta).clamp(0, 10) as u8;
                }
                editor.typing = false;
            }
            EditAction::Aggression(delta) => {
                if editor.draft.skill.is_some() {
                    editor.draft.aggression =
                        (i16::from(editor.draft.aggression) + delta).clamp(1, 10) as u8;
                }
                editor.typing = false;
            }
            EditAction::Pace(delta) => {
                if editor.draft.skill.is_some() {
                    editor.draft.pace = (i16::from(editor.draft.pace) + delta).clamp(1, 10) as u8;
                }
                editor.typing = false;
            }
            EditAction::Car(delta) => {
                let cars: Vec<_> = menu
                    .catalog
                    .cars
                    .iter()
                    .filter(|c| c.error.is_none())
                    .collect();
                if !cars.is_empty() {
                    let current = cars
                        .iter()
                        .position(|c| {
                            c.path == editor.draft.car && c.index == editor.draft.car_index
                        })
                        .unwrap_or(0);
                    let car = cars[page(current, delta, cars.len(), 1)];
                    editor.draft.car = car.path.clone();
                    editor.draft.car_index = car.index;
                }
                editor.typing = false;
            }
            EditAction::Save => {
                editor.draft.name = editor.draft.name.trim().to_owned();
                editor.draft.folder = editor.draft.folder.trim().to_owned();
                if editor.multiplayer {
                    ensure!(
                        editor.draft.controller == "human",
                        "Multiplayer profiles must be human"
                    );
                    editor.draft.validate()?;
                } else {
                    let mut drivers = menu.drivers.clone();
                    if editor.existing {
                        let driver = drivers
                            .iter_mut()
                            .find(|d| d.id == editor.draft.id)
                            .context("This profile no longer exists")?;
                        *driver = editor.draft.clone();
                    } else {
                        drivers.push(editor.draft.clone());
                    }
                    profiles::validate_collection(&drivers)?;
                }
                let directory = menu.driver_settings.clone();
                let draft = editor.draft.clone();
                let multiplayer = editor.multiplayer;
                menu.write_now(
                    move || {
                        profiles::save(&directory, &draft)?;
                        Ok(draft)
                    },
                    move |menu, result| match result {
                        Ok(draft) => {
                            menu.modals.profile_editor = None;
                            finish_save(menu, draft, multiplayer);
                            driver_picker::refresh(menu, Some(menu.driver_slot));
                        }
                        Err(error) => finish_error(menu, "profile", error),
                    },
                )?;
                editor.typing = false;
                editor.capturing = None;
                editor.status = "Saving profile…".into();
            }
            EditAction::Delete => {
                ensure!(
                    !editor.multiplayer,
                    "Cannot delete the multiplayer profile here"
                );
                editor.deleting = true;
                editor.typing = false;
            }
            EditAction::ConfirmDelete => {
                ensure!(editor.existing && editor.deleting, "Confirm deletion first");
                let index = menu
                    .drivers
                    .iter()
                    .position(|d| d.id == editor.draft.id)
                    .context("This profile no longer exists")?;
                let directory = menu.driver_settings.clone();
                let id = editor.draft.id.clone();
                menu.write_now(
                    move || profiles::remove(&directory, &id),
                    move |menu, result| match result {
                        Ok(()) => {
                            menu.modals.profile_editor = None;
                            finish_delete(menu, index);
                            driver_picker::refresh(menu, None);
                        }
                        Err(error) => finish_error(menu, "profile deletion", error),
                    },
                )?;
                editor.status = "Deleting profile…".into();
            }
        }
        Ok(false)
    })();
    match result {
        Ok(true) => driver_picker::refresh(
            menu,
            matches!(action, EditAction::Save).then_some(menu.driver_slot),
        ),
        Ok(false) => menu.modals.profile_editor = Some(editor),
        Err(e) => {
            editor.status = format!("{e:#}");
            menu.modals.profile_editor = Some(editor);
        }
    }
    menu.dirty = true;
}

fn finish_save(menu: &mut Menu, draft: Driver, multiplayer: bool) {
    menu.status = format!("Saved {}.", draft.name);
    if multiplayer {
        menu.multiplayer_profile = Some(draft);
        if menu.setup_mode == setup::Mode::Multiplayer {
            setup::update_multiplayer_host(menu);
        }
        if let Some(args) = menu.multiplayer_join.take()
            && !menu.saves.quitting
            && let Err(error) = lobby::join(menu, args)
        {
            menu.report_error(format!("Cannot join private lobby: {error:#}"));
        }
        return;
    }
    let index = menu.drivers.iter().position(|d| d.id == draft.id);
    menu.driver_slot = index.unwrap_or(menu.drivers.len());
    if let Some(index) = index {
        menu.drivers[index] = draft;
    } else {
        menu.drivers.push(draft);
    }
    if let Some(row) = menu.roster.iter().position(|i| *i == menu.driver_slot) {
        menu.focus = MenuFocus::Roster;
        menu.roster_row = row;
    } else {
        menu.focus = MenuFocus::Profiles;
    }
    menu.profile_page = menu
        .available_profiles()
        .iter()
        .position(|i| *i == menu.driver_slot)
        .unwrap_or(0)
        / menu.profile_rows();
}

fn finish_delete(menu: &mut Menu, index: usize) {
    let deleted = menu.drivers.remove(index);
    menu.roster.retain(|&i| i != index);
    for slot in &mut menu.roster {
        *slot -= usize::from(*slot > index);
    }
    menu.roster_row = menu.roster_row.min(menu.roster.len().saturating_sub(1));
    menu.driver_slot = menu.available_profiles().first().copied().unwrap_or(0);
    menu.profile_page = 0;
    menu.modals.car_dropdown = false;
    if menu.roster.is_empty() {
        menu.focus = MenuFocus::Profiles;
    }
    menu.status = format!("Deleted {}.", deleted.name);
}

fn finish_error(menu: &mut Menu, what: &str, error: anyhow::Error) {
    menu.save_failed(what, error);
    if let Some(editor) = &mut menu.modals.profile_editor {
        editor.status = menu.status.clone();
    }
}

pub fn sliders(
    mut menu: ResMut<Menu>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Option<Res<Touches>>,
    window: Single<&Window>,
    sliders: Query<(&ColorSlider, &RelativeCursorPosition, &Interaction)>,
    mut dragging: Local<Option<(usize, usize)>>,
) {
    if menu.saves.explicit.is_some() {
        *dragging = None;
        return;
    }
    // On Android one finger drags as the left button does on desktop; a
    // second finger ends the drag.
    let finger = touches
        .as_deref()
        .filter(|touches| menu.android_app() && touches.iter().count() == 1);
    let finger_started = finger.is_some_and(Touches::any_just_pressed);
    let Some(editor) = &mut menu.modals.profile_editor else {
        *dragging = None;
        return;
    };
    if editor.deleting
        || editor.capturing.is_some()
        || !window.focused
        || !(mouse.pressed(MouseButton::Left) || finger.is_some())
    {
        *dragging = None;
        return;
    }
    if mouse.just_pressed(MouseButton::Left) || finger_started {
        *dragging = sliders.iter().find_map(|(s, cursor, interaction)| {
            (cursor.cursor_over && *interaction == Interaction::Pressed).then_some((s.0, s.1))
        });
    }
    let Some((color, channel)) = *dragging else {
        return;
    };
    let Some((_, cursor, _)) = sliders
        .iter()
        .find(|(s, _, _)| s.0 == color && s.1 == channel)
    else {
        return;
    };
    let Some(position) = cursor.normalized else {
        return;
    };
    let value = ((position.x + 0.5).clamp(0., 1.) * 255.).round() as u8;
    if shown_paint(&editor.draft, color)[channel] != value {
        paint_mut(&mut editor.draft, color)[channel] = value;
        editor.typing = false;
        menu.dirty = true;
    }
}

fn paint_colors(commands: &mut Commands, panel: Entity, d: &Driver) {
    for color in 0..PAINTS {
        let rgb = shown_paint(d, color);
        let x = 340. + color as f32 * 195.;
        label(
            commands,
            panel,
            ["Color 1", "Color 2", "Helmet"][color],
            x,
            275.,
            18.,
            BLUE,
        );
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(x + 84.),
                top: px(268.),
                width: px(98.),
                height: px(26.),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(Color::srgb_u8(rgb[0], rgb[1], rgb[2])),
            BorderColor::all(INK),
            ChildOf(panel),
        ));
        for (channel, value) in rgb.into_iter().enumerate() {
            let y = 312. + channel as f32 * 36.;
            label(
                commands,
                panel,
                ["R", "G", "B"][channel],
                x,
                y + 3.,
                17.,
                BLUE,
            );
            let slider = commands
                .spawn((
                    Button,
                    ColorSlider(color, channel),
                    RelativeCursorPosition::default(),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(x + 20.),
                        top: px(y),
                        width: px(72.),
                        height: px(23.),
                        border: UiRect::all(px(1)),
                        ..default()
                    },
                    BackgroundColor(MUTED),
                    BorderColor::all(INK),
                    ChildOf(panel),
                ))
                .id();
            commands.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0.),
                    top: px(0.),
                    width: percent(f32::from(value) / 255. * 100.),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(BLUE),
                ChildOf(slider),
            ));
            label(
                commands,
                panel,
                value.to_string(),
                x + 98.,
                y + 3.,
                17.,
                INK,
            );
            control(
                commands,
                panel,
                "-",
                [x + 133., y, 22., 23.],
                EditAction::Color(color, channel, -1),
            );
            control(
                commands,
                panel,
                "+",
                [x + 160., y, 22., 23.],
                EditAction::Color(color, channel, 1),
            );
        }
    }
    let x = 340. + HELMET as f32 * 195.;
    if d.helmet_color.is_some() {
        control(
            commands,
            panel,
            "Use Color 2",
            [x, 414., 182., 30.],
            EditAction::ClearHelmet,
        );
    } else {
        label(commands, panel, "Same as Color 2", x, 420., 14., INK);
    }
}

#[cfg(test)]
pub fn capture(menu: &mut Menu, keys: &ButtonInput<Key>, physical: Option<&ButtonInput<KeyCode>>) {
    capture_input(menu, keys, physical, None);
}

fn binding_warning(menu: &Menu, editor: &Editor) -> String {
    let bindings = menu
        .preferences
        .as_ref()
        .map(|args| args.preferences.keybinds.clone())
        .unwrap_or_default();
    let conflicts = if editor.multiplayer {
        bindings.driving_conflicts(&editor.draft.bindings, None)
    } else {
        bindings.profile_conflicts(&editor.draft)
    };
    reverserally_engine::keybinds::warning_text(&conflicts)
}

pub(crate) fn control_count(multiplayer: bool) -> usize {
    DRIVING_ACTIONS.len() - usize::from(multiplayer)
}

/// Both Settings and the profile editor validate a copy before publishing it.
pub(crate) fn rebound_controls(
    mut bindings: [String; 4],
    mut recovery: Option<String>,
    multiplayer: bool,
    row: usize,
    binding: Option<String>,
) -> Result<([String; 4], Option<String>)> {
    ensure!(row < control_count(multiplayer), "Invalid profile action");
    if row == bindings.len() {
        recovery = binding;
    } else {
        bindings[row] = binding.context("A driving key is required")?;
        // Older multiplayer profiles can have a recovery key even though
        // recovery is unavailable online. Allow that key to be reassigned.
        if multiplayer && recovery.as_ref() == Some(&bindings[row]) {
            recovery = None;
        }
    }
    profiles::validate_profile_keys(&bindings, recovery.as_deref())?;
    Ok((bindings, recovery))
}

/// No input this frame, a valid binding, or a rejected physical key.
pub(crate) fn captured_key(
    physical: Option<&ButtonInput<KeyCode>>,
    controller: Option<String>,
) -> Option<Result<String>> {
    if let Some(button) = controller {
        return Some(Ok(button));
    }
    let key = physical?.get_just_pressed().next()?;
    Some(
        reverserally_core::input::binding_name(*key)
            .map(str::to_owned)
            .context("That key is reserved or unsupported. Choose another key."),
    )
}

pub fn capture_input(
    menu: &mut Menu,
    keys: &ButtonInput<Key>,
    physical: Option<&ButtonInput<KeyCode>>,
    pads: Option<&reverserally_visual::gamepad::Gamepads>,
) {
    let Some(editor) = &mut menu.modals.profile_editor else {
        return;
    };
    if keys.just_pressed(Key::Escape) {
        editor.capturing = None;
        editor.status.clear();
        menu.dirty = true;
        return;
    }
    let Some(action) = editor.capturing else {
        return;
    };
    if action == 4 && keys.just_pressed(Key::Backspace) {
        editor.draft.recovery_binding = None;
        editor.capturing = None;
        editor.status.clear();
        menu.dirty = true;
        return;
    }
    let controller = pads.and_then(|pads| pads.capture());
    if action == 5 {
        if let Some((slot, _)) = controller.as_deref().and_then(profiles::gamepad_binding) {
            editor.draft.bindings = profiles::gamepad_bindings(slot);
            editor.draft.recovery_binding =
                (!editor.multiplayer).then(|| format!("Pad{}:South", slot + 1));
            editor.capturing = None;
            editor.status = format!("Controller {} assigned.", slot + 1);
            menu.dirty = true;
        }
        return;
    }
    let Some(key) = captured_key(physical, controller) else {
        return;
    };
    let draft = &mut editor.draft;
    match key.and_then(|key| {
        rebound_controls(
            draft.bindings.clone(),
            draft.recovery_binding.clone(),
            editor.multiplayer,
            action,
            Some(key),
        )
    }) {
        Ok((bindings, recovery)) => {
            draft.bindings = bindings;
            draft.recovery_binding = recovery;
            editor.capturing = None;
            editor.status.clear();
        }
        Err(error) => editor.status = error.to_string(),
    }
    menu.dirty = true;
}

pub fn keyboard(menu: &mut Menu, keys: &ButtonInput<Key>) {
    if menu.saves.explicit.is_some() {
        return;
    }
    if keys.just_pressed(Key::Escape) {
        act(menu, EditAction::Cancel);
        return;
    }
    let desktop = !menu.android_app();
    let Some(editor) = &mut menu.modals.profile_editor else {
        return;
    };
    if editor.deleting {
        return;
    }
    if !editor.typing {
        let controls = desktop && editor.draft.controller == "human";
        if controls && keys.any_just_pressed([Key::ArrowDown, Key::ArrowUp]) {
            let rows = control_count(editor.multiplayer);
            let delta = if keys.just_pressed(Key::ArrowUp) {
                -1
            } else {
                1
            };
            let next = page(editor.control_row.unwrap_or(rows), delta, rows + 1, 1);
            editor.control_row = (next < rows).then_some(next);
            menu.dirty = true;
        } else if keys.just_pressed(Key::Space) {
            let action = editor
                .control_row
                .filter(|_| controls)
                .map_or(EditAction::Save, EditAction::Binding);
            act(menu, action);
        } else if controls && editor.control_row.is_some() && keys.just_pressed(Key::Enter) {
            act(menu, EditAction::Save);
        }
        return;
    }
    if keys.just_pressed(Key::Enter) {
        editor.typing = false;
        menu.dirty = true;
        return;
    }
    let field = editor.field;
    let (text, limit) = (field.text(&mut editor.draft), field.limit());
    if keys.just_pressed(Key::Backspace) {
        if editor.replace_name {
            text.clear();
        } else {
            text.pop();
        }
        editor.replace_name = false;
        menu.dirty = true;
    }
    for key in keys.get_just_pressed() {
        let input = match key {
            Key::Character(text) => text.as_str(),
            Key::Space => " ",
            _ => continue,
        };
        if editor.replace_name {
            text.clear();
            editor.replace_name = false;
        }
        for ch in input.chars().filter(|&c| field.accepts(c)) {
            if text.chars().count() < limit {
                text.push(ch);
            }
        }
        menu.dirty = true;
    }
}

pub fn paint(commands: &mut Commands, root: Entity, menu: &Menu) {
    let Some(editor) = &menu.modals.profile_editor else {
        return;
    };
    let panel = modal_panel(commands, root);
    commands.entity(panel).insert(Node {
        position_type: PositionType::Absolute,
        left: px(40),
        top: px(30),
        width: px(960),
        height: px(710),
        border: UiRect::all(px(3)),
        ..default()
    });
    let d = &editor.draft;
    label(
        commands,
        panel,
        if editor.deleting {
            "Delete driver"
        } else if editor.multiplayer {
            "Edit multiplayer profile"
        } else if editor.existing {
            "Edit driver"
        } else {
            "New driver"
        },
        35.,
        23.,
        24.,
        RED,
    );
    line(commands, panel, 25., 70., 905.);
    if editor.deleting {
        label(
            commands,
            panel,
            format!("Delete {} and all their statistics?", d.name),
            40.,
            125.,
            21.,
            INK,
        );
        label(
            commands,
            panel,
            "This also removes the driver from the current race roster.",
            40.,
            175.,
            18.,
            INK,
        );
        control(
            commands,
            panel,
            "Delete",
            [615., 658., 145., 38.],
            EditAction::ConfirmDelete,
        );
    } else {
        label(commands, panel, "Name", 40., 110., 20., BLUE);
        button(
            commands,
            panel,
            &d.name,
            [185., 102., 735., 38.],
            Some(Action::EditProfile(EditAction::Name)),
            false,
            editor.typing && editor.field == Field::Name,
        );
        if !editor.multiplayer {
            // The title row's free side holds the folder the picker files
            // this driver under.
            label(commands, panel, "Folder", 535., 25., 20., BLUE);
            button(
                commands,
                panel,
                if d.folder.is_empty() && !(editor.typing && editor.field == Field::Folder) {
                    "None"
                } else {
                    &d.folder
                },
                [620., 17., 300., 38.],
                Some(Action::EditProfile(EditAction::Folder)),
                false,
                editor.typing && editor.field == Field::Folder,
            );
        }
        label(commands, panel, "Short name", 40., 164., 20., BLUE);
        button(
            commands,
            panel,
            &d.short_name,
            [185., 156., 110., 38.],
            Some(Action::EditProfile(EditAction::ShortName)),
            false,
            editor.typing && editor.field == Field::ShortName,
        );
        label(commands, panel, "Controller", 340., 164., 20., BLUE);
        if !editor.multiplayer {
            control(
                commands,
                panel,
                &d.controller,
                [485., 156., 140., 38.],
                EditAction::Controller,
            );
        } else {
            label(commands, panel, "human", 485., 164., 20., INK);
        }
        if let Some(skill) = d.skill {
            label(
                commands,
                panel,
                format!("Fixed: {skill}"),
                650.,
                164.,
                20.,
                BLUE,
            );
            control(
                commands,
                panel,
                "-",
                [810., 156., 45., 38.],
                EditAction::Skill(-1),
            );
            control(
                commands,
                panel,
                "+",
                [865., 156., 45., 38.],
                EditAction::Skill(1),
            );
        }
        label(commands, panel, "Car", 40., 219., 20., BLUE);
        let name = menu
            .catalog
            .cars
            .iter()
            .find(|c| c.path == d.car && c.index == d.car_index)
            .map_or("Choose car", |c| c.name.as_str());
        label(
            commands,
            panel,
            name.chars().take(35).collect::<String>(),
            185.,
            219.,
            20.,
            INK,
        );
        control(
            commands,
            panel,
            "<",
            [810., 211., 45., 38.],
            EditAction::Car(-1),
        );
        control(
            commands,
            panel,
            ">",
            [865., 211., 45., 38.],
            EditAction::Car(1),
        );
        if d.controller == "human" {
            crate::options::profile_controls(commands, panel, editor);
        }
        if d.skill.is_some() {
            label(
                commands,
                panel,
                format!("Dynamic pace: {}", d.pace),
                340.,
                552.,
                20.,
                BLUE,
            );
            control(
                commands,
                panel,
                "-",
                [645., 544., 45., 38.],
                EditAction::Pace(-1),
            );
            control(
                commands,
                panel,
                "+",
                [700., 544., 45., 38.],
                EditAction::Pace(1),
            );
            label(
                commands,
                panel,
                format!("Consistency: {}", d.consistency),
                340.,
                464.,
                20.,
                BLUE,
            );
            control(
                commands,
                panel,
                "-",
                [645., 456., 45., 38.],
                EditAction::Consistency(-1),
            );
            control(
                commands,
                panel,
                "+",
                [700., 456., 45., 38.],
                EditAction::Consistency(1),
            );
            label(
                commands,
                panel,
                format!("Aggression: {}", d.aggression),
                340.,
                508.,
                20.,
                BLUE,
            );
            control(
                commands,
                panel,
                "-",
                [645., 500., 45., 38.],
                EditAction::Aggression(-1),
            );
            control(
                commands,
                panel,
                "+",
                [700., 500., 45., 38.],
                EditAction::Aggression(1),
            );
            label(
                commands,
                panel,
                "GR2 only: consistency 10 = no mistakes, aggression 10 = boldest",
                340.,
                592.,
                14.,
                INK,
            );
        }
        paint_colors(commands, panel, d);
        label(commands, panel, "Selected car", 40., 275., 18., BLUE);
        if let Some(image) = &editor.preview_image {
            commands.spawn((
                Text::new(&editor.preview_notice),
                TextFont {
                    font_size: FontSize::Px(13.),
                    ..default()
                },
                TextColor(INK),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(40.),
                    top: px(302.),
                    width: px(256.),
                    height: px(54.),
                    overflow: Overflow::clip(),
                    ..default()
                },
                ChildOf(panel),
            ));
            let size = if d.controller != "human" {
                206.
            } else if editor.preview_notice.is_empty() {
                220.
            } else {
                176.
            };
            commands.spawn((
                ImageNode::new(image.clone()),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(if d.controller == "human" {
                        40. + (255. - size) / 2.
                    } else {
                        40.
                    }),
                    top: px(if d.controller == "human" {
                        534. - size
                    } else {
                        358.
                    }),
                    width: px(size),
                    height: px(size),
                    ..default()
                },
                ChildOf(panel),
            ));
        } else {
            commands.spawn((
                Text::new(&editor.preview_notice),
                TextFont {
                    font_size: FontSize::Px(16.),
                    ..default()
                },
                TextColor(INK),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(40.),
                    top: px(340.),
                    width: px(255.),
                    height: px(200.),
                    overflow: Overflow::clip(),
                    ..default()
                },
                ChildOf(panel),
            ));
        }
        if d.controller == "human" {
            for (name, y, action) in [
                (
                    if editor.capturing == Some(5) {
                        "Press a pad button…"
                    } else {
                        "Assign controller"
                    },
                    544.,
                    EditAction::GamepadBindings,
                ),
                ("Restore default keys", 585., EditAction::DefaultBindings),
            ] {
                layout::button_sized(
                    commands,
                    panel,
                    name,
                    [40., y, 255., 34.],
                    Some(Action::EditProfile(action)),
                    ButtonStyle {
                        selected: false,
                        outlined: true,
                        color: INK,
                    },
                    Some(16.),
                );
            }
        }
        if editor.existing && !editor.multiplayer && editor.capturing.is_none() {
            control(
                commands,
                panel,
                "Delete...",
                [40., 658., 140., 38.],
                EditAction::Delete,
            );
        }
        if editor.capturing.is_none() {
            control(
                commands,
                panel,
                "Save",
                [615., 658., 145., 38.],
                EditAction::Save,
            );
        }
    }
    let notice = if editor.status.is_empty() && editor.capturing.is_none() {
        binding_warning(menu, editor)
    } else {
        editor.status.clone()
    };
    commands.spawn((
        Text::new(notice),
        TextFont {
            font_size: FontSize::Px(14.),
            ..default()
        },
        TextColor(RED),
        Node {
            position_type: PositionType::Absolute,
            left: px(40.),
            top: px(622.),
            width: px(880.),
            ..default()
        },
        ChildOf(panel),
    ));
    let (cancel, width) = if editor.capturing.is_some() {
        ("Cancel input", 200.)
    } else {
        ("Cancel", 145.)
    };
    control(
        commands,
        panel,
        cancel,
        [920. - width, 658., width, 38.],
        EditAction::Cancel,
    );
}

pub(crate) const DRIVING_ACTIONS: [&str; 5] = [
    "Accelerate",
    "Brake / reverse",
    "Steer left",
    "Steer right",
    "Recover",
];

pub(crate) fn binding_label(binding: &str) -> String {
    let Some((slot, control)) = profiles::gamepad_binding(binding) else {
        return reverserally_engine::keybinds::Keybinds::key_label(binding).to_owned();
    };
    let name = match profiles::GAMEPAD_CONTROLS[control] {
        "South" => "A",
        "East" => "B",
        "North" => "Y",
        "West" => "X",
        "LeftTrigger" => "LB",
        "RightTrigger" => "RB",
        "LeftTrigger2" => "LT",
        "RightTrigger2" => "RT",
        "LeftStickX-" => "LS <",
        "LeftStickX+" => "LS >",
        "LeftStickY-" => "LS v",
        "LeftStickY+" => "LS ^",
        "RightStickX-" => "RS <",
        "RightStickX+" => "RS >",
        "RightStickY-" => "RS v",
        "RightStickY+" => "RS ^",
        "DPadLeft" => "D <",
        "DPadRight" => "D >",
        "DPadUp" => "D ^",
        "DPadDown" => "D v",
        "LeftThumb" => "LS btn",
        "RightThumb" => "RS btn",
        "LeftZ-" => "LZ -",
        "LeftZ+" => "LZ +",
        "RightZ-" => "RZ -",
        "RightZ+" => "RZ +",
        name => name,
    };
    format!("{}: {name}", slot + 1)
}
fn control(
    commands: &mut Commands,
    parent: Entity,
    text: &str,
    rect: [f32; 4],
    action: EditAction,
) {
    button(
        commands,
        parent,
        text,
        rect,
        Some(Action::EditProfile(action)),
        false,
        true,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gamepad_assignment_remapping_and_cancel_stay_in_the_draft_until_saved() {
        use bevy::input::gamepad::GamepadButton;
        use reverserally_core::input::{controller_app, controller_button};
        use reverserally_visual::gamepad::Gamepads;
        let dir = std::env::temp_dir().join(format!("rr-gamepad-{}", profiles::new_id()));
        let mut menu = Menu {
            drivers: profiles::load(&dir).unwrap().drivers,
            driver_settings: dir.clone(),
            ..default()
        };
        let (mut app, entity) = controller_app();
        let keys = ButtonInput::default();
        open(&mut menu, Some(0));
        act(&mut menu, EditAction::GamepadBindings);
        controller_button(&mut app, entity, GamepadButton::South, 1.);
        app.update();
        capture_input(
            &mut menu,
            &keys,
            None,
            Some(app.world().resource::<Gamepads>()),
        );
        assert_eq!(
            menu.modals.profile_editor.as_ref().unwrap().draft.bindings,
            profiles::gamepad_bindings(0)
        );
        assert_eq!(menu.drivers[0].bindings, profiles::default_bindings());
        act(&mut menu, EditAction::Binding(0));
        controller_button(&mut app, entity, GamepadButton::DPadUp, 1.);
        app.update();
        capture_input(
            &mut menu,
            &keys,
            None,
            Some(app.world().resource::<Gamepads>()),
        );
        assert_eq!(
            menu.modals.profile_editor.as_ref().unwrap().draft.bindings[0],
            "Pad1:DPadUp"
        );
        act(&mut menu, EditAction::Save);
        menu.wait_for_save();
        assert_eq!(profiles::read(&dir).unwrap()[0].bindings[0], "Pad1:DPadUp");
        open(&mut menu, Some(0));
        act(&mut menu, EditAction::DefaultBindings);
        act(&mut menu, EditAction::Cancel);
        assert_eq!(menu.drivers[0].bindings[0], "Pad1:DPadUp");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn key_capture_rejects_conflicts_and_reserved_keys_and_can_cancel() {
        let mut menu = Menu {
            drivers: profiles::defaults().unwrap(),
            ..default()
        };
        open(&mut menu, Some(0));
        act(&mut menu, EditAction::Binding(0));
        let mut physical = ButtonInput::default();
        let mut logical = ButtonInput::default();
        physical.press(KeyCode::Space);
        capture(&mut menu, &logical, Some(&physical));
        assert_eq!(
            menu.modals.profile_editor.as_ref().unwrap().capturing,
            Some(0)
        );
        physical.reset_all();
        physical.press(KeyCode::ArrowDown);
        capture(&mut menu, &logical, Some(&physical));
        assert_eq!(
            menu.modals.profile_editor.as_ref().unwrap().draft.bindings[0],
            "ArrowUp"
        );
        physical.reset_all();
        physical.press(KeyCode::KeyW);
        capture(&mut menu, &logical, Some(&physical));
        assert_eq!(
            menu.modals.profile_editor.as_ref().unwrap().draft.bindings[0],
            "KeyW"
        );
        act(&mut menu, EditAction::Binding(1));
        logical.press(Key::Escape);
        capture(&mut menu, &logical, None);
        assert!(menu.modals.profile_editor.is_some());
        assert!(
            menu.modals
                .profile_editor
                .as_ref()
                .unwrap()
                .capturing
                .is_none()
        );
        assert_eq!(menu.drivers[0].bindings[0], "ArrowUp");
    }

    #[test]
    fn recovery_capture_save_clear_and_defaults_are_profile_specific() {
        let dir = std::env::temp_dir().join(format!("rr-recovery-key-{}", profiles::new_id()));
        let mut menu = Menu {
            drivers: profiles::load(&dir).unwrap().drivers,
            driver_settings: dir.clone(),
            ..default()
        };
        open(&mut menu, Some(0));
        act(&mut menu, EditAction::Binding(4));
        let mut physical = ButtonInput::default();
        let mut logical = ButtonInput::default();
        physical.press(KeyCode::ArrowUp);
        capture(&mut menu, &logical, Some(&physical));
        assert_eq!(
            menu.modals.profile_editor.as_ref().unwrap().capturing,
            Some(4)
        );
        physical.reset_all();
        physical.press(KeyCode::KeyB);
        capture(&mut menu, &logical, Some(&physical));
        assert_eq!(menu.drivers[0].recovery_binding.as_deref(), Some("KeyT"));
        act(&mut menu, EditAction::Save);
        menu.wait_for_save();
        assert_eq!(
            profiles::read(&dir).unwrap()[0].recovery_binding.as_deref(),
            Some("KeyB")
        );
        open(&mut menu, Some(0));
        act(&mut menu, EditAction::Binding(0));
        capture(&mut menu, &logical, Some(&physical));
        assert_eq!(
            menu.modals.profile_editor.as_ref().unwrap().capturing,
            Some(0)
        );
        act(&mut menu, EditAction::Binding(4));
        logical.press(Key::Backspace);
        capture(&mut menu, &logical, None);
        assert!(
            menu.modals
                .profile_editor
                .as_ref()
                .unwrap()
                .draft
                .recovery_binding
                .is_none()
        );
        act(&mut menu, EditAction::Save);
        menu.wait_for_save();
        assert!(profiles::read(&dir).unwrap()[0].recovery_binding.is_none());
        open(&mut menu, Some(0));
        act(&mut menu, EditAction::DefaultBindings);
        assert_eq!(
            menu.modals
                .profile_editor
                .as_ref()
                .unwrap()
                .draft
                .recovery_binding
                .as_deref(),
            Some("KeyT")
        );
        act(&mut menu, EditAction::Cancel);
        open(&mut menu, None);
        assert!(
            menu.modals
                .profile_editor
                .as_ref()
                .unwrap()
                .draft
                .recovery_binding
                .is_none()
        );
        act(&mut menu, EditAction::DefaultBindings);
        assert!(
            menu.modals
                .profile_editor
                .as_ref()
                .unwrap()
                .draft
                .recovery_binding
                .is_none()
        );
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn drafts_cancel_save_validate_and_delete_without_reassigning_roster() {
        let dir = std::env::temp_dir().join(format!("rr-editor-{}", profiles::new_id()));
        let mut menu = Menu {
            drivers: profiles::load(&dir).unwrap().drivers,
            driver_settings: dir.clone(),
            roster: vec![6, 0, 2],
            ..default()
        };
        let selected: Vec<_> = menu
            .roster
            .iter()
            .map(|i| menu.drivers[*i].id.clone())
            .collect();
        open(&mut menu, Some(0));
        menu.modals.profile_editor.as_mut().unwrap().draft.name = "Discard".into();
        act(&mut menu, EditAction::Cancel);
        assert_eq!(menu.drivers[0].name, "Player");
        open(&mut menu, Some(0));
        menu.modals.profile_editor.as_mut().unwrap().draft.name = "AI 1".into();
        act(&mut menu, EditAction::Save);
        menu.wait_for_save();
        assert!(menu.modals.profile_editor.is_some());
        assert_eq!(profiles::read(&dir).unwrap()[0].name, "Player");
        menu.modals.profile_editor.as_mut().unwrap().draft.name = "Renamed".into();
        act(&mut menu, EditAction::Save);
        menu.wait_for_save();
        assert_eq!(menu.drivers[0].id, selected[1]);
        open(&mut menu, Some(0));
        act(&mut menu, EditAction::Delete);
        act(&mut menu, EditAction::ConfirmDelete);
        menu.wait_for_save();
        let remaining: Vec<_> = menu
            .roster
            .iter()
            .map(|i| menu.drivers[*i].id.clone())
            .collect();
        assert_eq!(remaining, vec![selected[0].clone(), selected[2].clone()]);
        for _ in 0..12 {
            open(&mut menu, None);
            act(&mut menu, EditAction::Save);
            menu.wait_for_save();
        }
        assert_eq!(menu.drivers.len(), profiles::defaults().unwrap().len() + 11);
        assert!(menu.profile_page > 0);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn short_name_typing_is_bounded_and_save_requires_all_three_characters() {
        let dir = std::env::temp_dir().join(format!("rr-editor-{}", profiles::new_id()));
        let mut menu = Menu {
            drivers: profiles::load(&dir).unwrap().drivers,
            driver_settings: dir.clone(),
            ..default()
        };
        open(&mut menu, Some(0));
        act(&mut menu, EditAction::ShortName);
        let mut keys = ButtonInput::default();
        keys.press(Key::Character("Åß3EXTRA".into()));
        keyboard(&mut menu, &keys);
        assert_eq!(
            menu.modals
                .profile_editor
                .as_ref()
                .unwrap()
                .draft
                .short_name,
            "Åß3"
        );
        assert_eq!(menu.drivers[0].short_name, "PLY");
        assert_eq!(
            menu.modals.profile_editor.as_ref().unwrap().draft.name,
            "Player"
        );
        act(&mut menu, EditAction::Cancel);
        assert_eq!(menu.drivers[0].short_name, "PLY");

        open(&mut menu, Some(0));
        act(&mut menu, EditAction::ShortName);
        keys.reset_all();
        keys.press(Key::Character("XY".into()));
        keyboard(&mut menu, &keys);
        act(&mut menu, EditAction::Save);
        menu.wait_for_save();
        assert!(
            menu.modals
                .profile_editor
                .as_ref()
                .unwrap()
                .status
                .contains("exactly 3")
        );
        assert_eq!(profiles::read(&dir).unwrap()[0].short_name, "PLY");
        keys.reset_all();
        keys.press(Key::Character("Z".into()));
        keyboard(&mut menu, &keys);
        act(&mut menu, EditAction::Save);
        menu.wait_for_save();
        assert!(menu.modals.profile_editor.is_none());
        assert_eq!(profiles::read(&dir).unwrap()[0].short_name, "XYZ");
        let captured = driver_roster([&menu.drivers[0]]);
        assert_eq!(captured[0]["short_name"], "XYZ");
        fs::remove_dir_all(dir).unwrap();
    }
}
