//! Desktop shortcuts and local driving controls.
use super::driving::ProfileAccess;
use super::*;
use crate::menu::{self, Menu, profile_editor};
use reverserally_engine::keybinds::{Bindings, Keybinds};

pub(super) fn device_bindings(keys: &Keybinds, profile: usize) -> &Bindings {
    match profile {
        0 => &keys.0,
        n => keys.controller(n - 1),
    }
}

fn select_page(editor: &mut Editor, index: usize) {
    editor.keybind_page = index;
    editor.row = 0;
    editor.keybind_focus = KeybindFocus::Shortcut;
    editor.tooltip = default();
}

fn group(editor: &Editor) -> &'static str {
    if editor.keybind_focus == KeybindFocus::Driving {
        "Driving"
    } else {
        KEYBIND_PAGES[editor.keybind_page].category
    }
}

fn first_page(category: &str) -> usize {
    KEYBIND_PAGES
        .iter()
        .position(|p| p.category == category)
        .unwrap()
}

pub(super) fn select_group(editor: &mut Editor, category: &str) {
    if category == "Driving" {
        editor.keybind_focus = KeybindFocus::Driving;
        editor.tooltip = default();
    } else if editor.keybind_focus == KeybindFocus::Driving
        && KEYBIND_PAGES[editor.keybind_page].category == category
    {
        editor.keybind_focus = KeybindFocus::Shortcut;
    } else {
        select_page(editor, first_page(category));
    }
}

pub(super) fn page(editor: &mut Editor, delta: i32) {
    if editor.keybind_focus == KeybindFocus::Driving {
        return;
    }
    let current = editor.keybind_page;
    let group = KEYBIND_PAGES[current].category;
    let first = first_page(group);
    let count = KEYBIND_PAGES[first..]
        .iter()
        .take_while(|p| p.category == group)
        .count();
    select_page(editor, first + menu::page(current - first, delta, count, 1));
}

pub(super) fn device(editor: &mut Editor, delta: i32) {
    let count = reverserally_engine::physics::world::MAX_DRIVERS + 1;
    editor.keybind_profile = menu::page(editor.keybind_profile, delta, count, 1);
}

pub(super) fn adjust_deadzone(editor: &mut Editor, delta: i32) {
    let value = (i32::from(editor.draft.stick_deadzone) + delta)
        .clamp(0, i32::from(settings::MAX_STICK_DEADZONE));
    if let Err(error) = editor.commit(STICK_DEADZONE, json!(value)) {
        editor.status = error.to_string();
    }
}

pub(super) fn navigate(
    editor: &mut Editor,
    keys: &ButtonInput<Key>,
    profiles_access: &mut ProfileAccess,
) {
    use KeybindFocus::*;
    if let Some(delta) = reverserally_core::input::menu_page_delta(keys) {
        if editor.keybind_focus == Driving {
            profiles_access.switch_driver(editor, delta);
        } else {
            page(editor, delta);
        }
    } else if keys.any_just_pressed([Key::ArrowLeft, Key::ArrowRight]) {
        let delta = if keys.just_pressed(Key::ArrowLeft) {
            -1
        } else {
            1
        };
        if editor.keybind_focus == Driving
            && editor.driving.row > 0
            && editor.driving.row == profiles_access.rows(editor.driving.driver)
        {
            adjust_deadzone(editor, delta);
        } else if editor.keybind_focus == Device {
            device(editor, delta);
        } else {
            let current = group(editor);
            let index = KEYBIND_GROUPS.iter().position(|&g| g == current).unwrap();
            let next = menu::page(index, delta, KEYBIND_GROUPS.len(), 1);
            select_group(editor, KEYBIND_GROUPS[next]);
        }
    } else if keys.any_just_pressed([Key::ArrowUp, Key::ArrowDown]) {
        let delta = if keys.just_pressed(Key::ArrowUp) {
            -1
        } else {
            1
        };
        if editor.keybind_focus == Driving {
            let rows = profiles_access.rows(editor.driving.driver);
            editor.driving.row = menu::page(editor.driving.row, delta, rows + 1, 1);
            editor.driving.error.clear();
            return;
        }
        let last = editor.fields().len() + 1;
        let current = match editor.keybind_focus {
            Device => 0,
            Defaults => last,
            _ => editor.row + 1,
        };
        let next = menu::page(current, delta, last + 1, 1);
        editor.keybind_focus = if next == 0 {
            Device
        } else if next == last {
            Defaults
        } else {
            editor.row = next - 1;
            Shortcut
        };
    } else if reverserally_core::input::menu_select(keys) {
        match editor.keybind_focus {
            Shortcut => editor.begin_edit(),
            Driving => profiles_access.begin(editor, editor.driving.row),
            Device => device(editor, 1),
            Defaults => editor.confirm_keybind_defaults = Some(false),
        }
    }
}

const LINE: Color = Color::srgb_u8(177, 201, 214);
pub(crate) const BINDING_HOVER: Color = Color::srgb_u8(239, 246, 250);
const SUBTLE: Color = Color::srgb_u8(63, 94, 111);

#[derive(Component)]
pub(super) struct Widget;

#[derive(Component)]
pub(super) struct RowText(usize, Color);

pub(super) fn highlight(
    editor: Res<Editor>,
    mut controls: Query<(&Action, &Interaction, &mut BackgroundColor), With<Widget>>,
    mut texts: Query<(&RowText, &mut TextColor)>,
) {
    if !editor.open || TABS[editor.tab].0 != "Keybinds" {
        return;
    }
    let selected = |i| editor.keybind_focus == KeybindFocus::Shortcut && editor.row == i;
    for (action, interaction, mut fill) in &mut controls {
        let hover = *interaction == Interaction::Hovered;
        let color = match *action {
            Action::Edit(i) if selected(i) => INK,
            Action::DrivingBinding(i) if i == editor.driving.row => INK,
            Action::KeybindDefaults if editor.keybind_focus == KeybindFocus::Defaults => BAR,
            Action::Edit(_) | Action::DrivingBinding(_) | Action::KeybindDefaults => {
                if hover {
                    BINDING_HOVER
                } else {
                    PAPER
                }
            }
            Action::KeybindProfile(_) if editor.keybind_focus == KeybindFocus::Device => SUBTLE,
            _ if hover => SUBTLE,
            _ => INK,
        };
        fill.set_if_neq(BackgroundColor(color));
    }
    for (row, mut color) in &mut texts {
        color.set_if_neq(TextColor(if selected(row.0) { PAPER } else { row.1 }));
    }
}

fn bar(commands: &mut Commands, parent: Entity, height: f32) -> Entity {
    commands
        .spawn((
            Node {
                height: px(height),
                flex_shrink: 0.,
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

fn spacer(commands: &mut Commands, parent: Entity) {
    commands.spawn((
        Node {
            flex_grow: 1.,
            ..default()
        },
        ChildOf(parent),
    ));
}

fn cell(commands: &mut Commands, parent: Entity, width: f32, left: bool) -> Entity {
    commands
        .spawn((
            Node {
                width: px(width),
                flex_shrink: 0.,
                padding: UiRect::left(px(if left { 14. } else { 0. })),
                justify_content: if left {
                    JustifyContent::Start
                } else {
                    JustifyContent::Center
                },
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

// Keep selector captions and values on the same baseline at every UI scale.
const SELECTOR_SIZE: f32 = 17.;

fn arrows(
    commands: &mut Commands,
    parent: Entity,
    value: &str,
    width: f32,
    action: fn(i32) -> Action,
) {
    let prev = button(commands, parent, "<", 36., action(-1), false);
    commands.entity(prev).insert(Widget);
    let name = cell(commands, parent, width, false);
    label(commands, name, value, SELECTOR_SIZE, INK);
    let next = button(commands, parent, ">", 36., action(1), false);
    commands.entity(next).insert(Widget);
}

fn driving(
    commands: &mut Commands,
    top: Entity,
    parent: Entity,
    editor: &Editor,
    session: Option<&reverserally_core::simulation::Simulation>,
    menu: Option<&Menu>,
) {
    let drivers = driving::drivers(session, menu);
    let edit = &editor.driving;
    let network = driving::network(session, menu);
    let Some(local) = drivers.get(edit.driver) else {
        let note = bar(commands, parent, 64.);
        if session.is_none() && menu.is_some() && drivers.is_empty() {
            let (message, action) = if network {
                ("No multiplayer profile yet.", "Create multiplayer profile…")
            } else {
                ("No human driver profiles yet.", "Create driver profile…")
            };
            label(commands, note, message, 17., SUBTLE);
            let row = bar(commands, parent, 40.);
            let create = button(commands, row, action, 330., Action::CreateProfile, false);
            commands.entity(create).insert(Widget);
        } else {
            label(
                commands,
                note,
                "No local driving controls are available in this session.",
                17.,
                SUBTLE,
            );
        }
        return;
    };
    label(commands, top, "Driver ", SELECTOR_SIZE, SUBTLE);
    if drivers.len() > 1 {
        // Keep both arrows in place when paging through different-length names.
        let longest = drivers
            .iter()
            .map(|driver| driver.name.chars().count())
            .max()
            .unwrap();
        let width = (longest as f32 * 11. + 20.).clamp(170., 460.);
        arrows(commands, top, local.name, width, Action::DrivingDriver);
    } else {
        label(commands, top, local.name, SELECTOR_SIZE, INK);
    }
    let recovery = (!network).then(|| session.is_none_or(|s| s.bridge.recovery_enabled));
    driving_table(
        commands,
        parent,
        DrivingTable {
            bindings: local.bindings,
            recovery: local.recovery,
            recovery_enabled: recovery,
            capture: edit.capturing.then_some(edit.row),
            focused: Some(edit.row),
            compact: false,
        },
    );
    let note = bar(commands, parent, 48.);
    let message = if edit.saving.is_some() {
        "Saving controls…".into()
    } else if local.profile.is_none() {
        "Changes apply to this session only.".into()
    } else {
        let profile = if network {
            "your multiplayer profile"
        } else {
            "this driver’s profile"
        };
        let resume = if session.is_some() {
            " and apply when you resume"
        } else {
            ""
        };
        format!("Bindings are saved to {profile}{resume}.")
    };
    label(commands, note, message, 16., SUBTLE);
    if !edit.error.is_empty() {
        label(commands, parent, &edit.error, 16., RED);
    } else {
        let conflicts = editor.draft.keybinds.driving_conflicts(
            local.bindings,
            local.recovery.filter(|_| recovery == Some(true)),
        );
        label(
            commands,
            parent,
            reverserally_engine::keybinds::warning_text(&conflicts),
            15.,
            RED,
        );
    }
    let row = bar(commands, parent, 48.);
    let name = cell(commands, row, 395., true);
    let focused = edit.row == profile_editor::control_count(network);
    if focused {
        commands
            .entity(name)
            .insert(BackgroundColor(INK))
            .entry::<Node>()
            .and_modify(|mut node| node.height = px(42.));
    }
    let ink = if focused { PAPER } else { INK };
    label(commands, name, STICK_DEADZONE.name, 17., ink);
    label(
        commands,
        name,
        "   (all controllers)",
        15.,
        if focused { PAPER } else { SUBTLE },
    );
    let value = cell(commands, row, 395., false);
    arrows(
        commands,
        value,
        &format!("{}%", editor.draft.stick_deadzone),
        86.,
        Action::StickDeadzone,
    );
}

pub(crate) fn profile_controls(
    commands: &mut Commands,
    panel: Entity,
    editor: &profile_editor::Editor,
) {
    let parent = column(commands, panel, 580., 0.);
    commands
        .entity(parent)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.position_type = PositionType::Absolute;
            node.left = px(340.);
            node.top = px(444.);
            node.flex_grow = 0.;
        });
    driving_table(
        commands,
        parent,
        DrivingTable {
            bindings: &editor.draft.bindings,
            recovery: editor.draft.recovery_binding.as_ref(),
            recovery_enabled: (!editor.multiplayer).then_some(true),
            capture: editor.capturing,
            focused: editor.control_row,
            compact: true,
        },
    );
}

struct DrivingTable<'a> {
    bindings: &'a [String; 4],
    recovery: Option<&'a String>,
    /// None when network authority excludes the recovery action.
    recovery_enabled: Option<bool>,
    capture: Option<usize>,
    focused: Option<usize>,
    compact: bool,
}

fn driving_table(commands: &mut Commands, parent: Entity, table: DrivingTable) {
    let compact = table.compact;
    let width = if compact { 290. } else { 395. };
    let header = bar(commands, parent, if compact { 25. } else { 36. });
    let title = if compact {
        "Driving controls"
    } else {
        "Action"
    };
    for (name, left) in [(title, true), ("Binding", false)] {
        let column = cell(commands, header, width, left);
        label(commands, column, name, 18., BLUE);
    }
    let bindings = table
        .bindings
        .iter()
        .map(Some)
        .chain(table.recovery_enabled.map(|_| table.recovery));
    for (i, (name, binding)) in profile_editor::DRIVING_ACTIONS
        .into_iter()
        .zip(bindings)
        .enumerate()
    {
        let focused = table.focused == Some(i);
        let row = binding_row(commands, parent, if compact { 30. } else { 46. }, focused);
        if compact {
            commands
                .entity(row)
                .insert(crate::menu::Action::EditProfile(
                    profile_editor::EditAction::Binding(i),
                ));
        } else {
            commands
                .entity(row)
                .insert((Widget, Action::DrivingBinding(i)));
        }
        let action = cell(commands, row, width, true);
        let muted = if focused { PAPER } else { SUBTLE };
        label(
            commands,
            action,
            name,
            if compact { 16. } else { 17. },
            if focused { PAPER } else { INK },
        );
        if i == 4 && table.recovery_enabled == Some(false) {
            label(commands, action, "   (disabled for this race)", 15., muted);
        }
        let slot = cell(commands, row, width, false);
        if table.capture == Some(i) {
            label(
                commands,
                slot,
                "Press a key or button…",
                if compact { 14. } else { 17. },
                PAPER,
            );
        } else if let Some(binding) = binding {
            keycap(commands, slot, profile_editor::binding_label(binding));
        } else {
            label(commands, slot, "Unbound", 15., muted);
        }
    }
}

fn binding_row(commands: &mut Commands, parent: Entity, height: f32, focused: bool) -> Entity {
    let row = bar(commands, parent, height);
    commands
        .entity(row)
        .insert((
            Button,
            BackgroundColor(if focused { INK } else { PAPER }),
            BorderColor::all(LINE),
        ))
        .entry::<Node>()
        .and_modify(|mut node| node.border = UiRect::bottom(px(1)));
    row
}

fn keycap(commands: &mut Commands, slot: Entity, name: String) {
    let cap = commands
        .spawn((
            Node {
                min_width: px(32),
                height: px(26),
                max_width: px(196),
                padding: UiRect::horizontal(px(8)),
                border: UiRect {
                    bottom: px(3),
                    ..UiRect::all(px(1))
                },
                border_radius: BorderRadius::all(px(4)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BorderColor::all(Color::srgb_u8(145, 175, 191)),
            BackgroundColor(FIELD),
            ChildOf(slot),
        ))
        .id();
    let len = name.chars().count();
    let size = if len > 18 { 13. } else { 16. };
    let shown = if len > 22 {
        format!("{}…", name.chars().take(21).collect::<String>())
    } else {
        name
    };
    label(commands, cap, shown, size, INK);
}

pub(super) fn paint(
    commands: &mut Commands,
    panel: Entity,
    body: Entity,
    editor: &Editor,
    menu: Option<&Menu>,
    session: Option<&reverserally_core::simulation::Simulation>,
) {
    let content = column(commands, body, 790., 0.);
    let top = bar(commands, content, 36.);
    label(commands, top, "Keybinds", 20., RED);
    spacer(commands, top);
    let active_group = group(editor);
    let device = editor.binding_device_label();
    if active_group != "Driving" {
        label(commands, top, "Device ", SELECTOR_SIZE, SUBTLE);
        arrows(commands, top, &device, 170., Action::KeybindProfile);
    }
    let tabs = bar(commands, content, 36.);
    commands
        .entity(tabs)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.margin = UiRect::top(px(8));
            node.column_gap = px(8);
        });
    for &category in KEYBIND_GROUPS {
        let tab = button(
            commands,
            tabs,
            category,
            0.,
            Action::KeybindGroup(category),
            category == active_group,
        );
        commands
            .entity(tab)
            .entry::<Node>()
            .and_modify(|mut node| node.flex_grow = 1.);
    }
    if active_group == "Driving" {
        driving(commands, top, content, editor, session, menu);
    } else {
        shortcuts(commands, content, editor);
    }
    let status = label(commands, panel, &editor.status, 14., RED);
    commands.entity(status).insert(Binding::Status);
    let footer = bar(commands, panel, 46.);
    commands
        .entity(footer)
        .insert(BorderColor::all(LINE))
        .entry::<Node>()
        .and_modify(|mut node| {
            node.border = UiRect::top(px(2));
            node.padding = UiRect::top(px(8));
        });
    let back = if editor.driving.capturing {
        "Cancel"
    } else {
        "Back"
    };
    button(commands, footer, back, 155., Action::Close, false);
    if active_group != "Driving" {
        spacer(commands, footer);
        let device = if editor.keybind_profile == 0 {
            "keyboard"
        } else {
            &device
        };
        let restore = button(
            commands,
            footer,
            format!("Restore {device} defaults"),
            368.,
            Action::KeybindDefaults,
            false,
        );
        commands
            .entity(restore)
            .insert((Widget, BorderColor::all(INK), BackgroundColor(PAPER)));
    }
}

fn shortcuts(commands: &mut Commands, content: Entity, editor: &Editor) {
    let page = &KEYBIND_PAGES[editor.keybind_page];
    let header = bar(commands, content, 36.);
    for name in ["Action", "Primary", "Alternate"] {
        let left = name == "Action";
        let column = cell(commands, header, if left { 390. } else { 200. }, left);
        label(commands, column, name, 18., BLUE);
    }
    let bindings = device_bindings(&editor.draft.keybinds, editor.keybind_profile);
    for (index, field) in page.fields.iter().enumerate() {
        let alternatives = &bindings[field.pointer.rsplit('/').next().unwrap()];
        let row = binding_row(commands, content, 33., false);
        commands
            .entity(row)
            .insert((Widget, Action::Edit(index)))
            .entry::<Node>()
            .and_modify(|mut node| {
                node.flex_shrink = 1.;
                node.min_height = px(29);
            });
        tooltips::region(commands, row, index);
        let action = cell(commands, row, 390., true);
        let name = label(commands, action, field.name, 17., INK);
        commands.entity(name).insert(RowText(index, INK));
        for n in 0..2 {
            let slot = cell(commands, row, 200., false);
            let Some(binding) = alternatives.get(n) else {
                let empty = label(
                    commands,
                    slot,
                    if n == 0 { "Unbound" } else { "—" },
                    15.,
                    SUBTLE,
                );
                commands.entity(empty).insert(RowText(index, SUBTLE));
                continue;
            };
            keycap(commands, slot, Keybinds::binding_label(binding));
        }
    }
    spacer(commands, content);
    let info = bar(commands, content, 44.);
    let context = label(commands, info, "", 15., INK);
    commands.entity(context).insert(Binding::Contexts);
    if page.fields.len() != page.total {
        spacer(commands, info);
        let range = format!(
            "{}–{} of {}",
            page.start + 1,
            page.start + page.fields.len(),
            page.total
        );
        arrows(commands, info, &range, 136., Action::KeybindPage);
    }
    let warning = label(commands, content, "", 15., RED);
    commands.entity(warning).insert(Binding::Warning);
}
