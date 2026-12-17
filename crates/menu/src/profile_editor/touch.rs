//! Mobile presentation of the shared editor state and actions.
use super::*;

#[cfg(feature = "android-spike")]
pub fn touch_text(menu: &Menu) -> Option<(String, i32)> {
    let editor = menu
        .modals
        .profile_editor
        .as_ref()
        .filter(|editor| editor.typing)?;
    let mut draft = editor.draft.clone();
    Some((
        editor.field.text(&mut draft).clone(),
        editor.field.limit() as i32,
    ))
}
#[cfg(feature = "android-spike")]
pub fn finish_touch_text(menu: &mut Menu, value: Option<String>) {
    if let Some(editor) = &mut menu.modals.profile_editor {
        if let Some(value) = value {
            let field = editor.field;
            *field.text(&mut editor.draft) = value
                .chars()
                .filter(|&c| field.accepts(c))
                .take(field.limit())
                .collect();
        }
        editor.typing = false;
        menu.dirty = true;
    }
}

pub fn draw(ui: &mut reverserally_core::touch_ui::Ui, root: Entity, menu: &Menu) {
    use reverserally_core::touch_ui::{self as skin, Tone};
    let editor = menu.modals.profile_editor.as_ref().unwrap();
    let driver = &editor.draft;
    let (body, footer) = ui.screen(
        root,
        if editor.deleting {
            "Delete profile?"
        } else if editor.existing {
            "Edit driver"
        } else {
            "New driver"
        },
        "",
        Some(Action::EditProfile(EditAction::Cancel)),
    );
    crate::menu::touch::scroll(ui.commands, body, "profile-editor");
    if editor.deleting {
        ui.title(body, format!("Delete {}?", driver.name));
        ui.note(
            body,
            "This removes the profile and its statistics from this device.",
        );
        ui.button(
            footer,
            "Delete profile",
            Some(Action::EditProfile(EditAction::ConfirmDelete)),
            Tone::Danger,
        );
        return;
    }
    let identity = ui.card(body);
    let row = ui.row(identity, 12.);
    let label = ui.column(row, 3.);
    ui.grow(label);
    ui.note(label, "NAME");
    ui.button(
        label,
        &driver.name,
        Some(Action::EditProfile(EditAction::Name)),
        Tone::Secondary,
    );
    let label = ui.column(row, 3.);
    ui.note(label, "SHORT NAME");
    ui.button(
        label,
        &driver.short_name,
        Some(Action::EditProfile(EditAction::ShortName)),
        Tone::Secondary,
    );
    let label = ui.column(row, 3.);
    ui.note(label, "DRIVER TYPE");
    ui.button(
        label,
        if driver.controller == "ai" {
            "AI"
        } else {
            "Human"
        },
        Some(Action::EditProfile(EditAction::Controller)),
        Tone::Secondary,
    );
    if !editor.multiplayer {
        let folder = ui.card(body);
        ui.note(folder, "FOLDER");
        ui.button(
            folder,
            if driver.folder.is_empty() {
                "None"
            } else {
                &driver.folder
            },
            Some(Action::EditProfile(EditAction::Folder)),
            Tone::Secondary,
        );
    }
    let car = ui.card(body);
    ui.note(car, "CAR");
    let row = ui.row(car, 10.);
    let name = menu
        .catalog
        .cars
        .iter()
        .find(|c| c.path == driver.car && c.index == driver.car_index)
        .map_or("Choose car", |c| c.name.as_str());
    let label = ui.text(row, name, 22., skin::TEXT);
    ui.grow(label);
    ui.button(
        row,
        "Previous",
        Some(Action::EditProfile(EditAction::Car(-1))),
        Tone::Secondary,
    );
    ui.button(
        row,
        "Next",
        Some(Action::EditProfile(EditAction::Car(1))),
        Tone::Secondary,
    );
    // The preview, or why it is still loading or unavailable.
    let preview = ui.row(car, 12.);
    if let Some(handle) = &editor.preview_image {
        crate::menu::touch::image(ui, preview, handle, 112.);
    }
    if !editor.preview_notice.is_empty() {
        let notice = ui.text(preview, &editor.preview_notice, 16., skin::MUTED);
        ui.grow(notice);
    }
    let colors = ui.row(body, 12.);
    for color in 0..PAINTS {
        let rgb = shown_paint(driver, color);
        let card = ui.card(if color == HELMET { body } else { colors });
        ui.grow(card);
        ui.title(
            card,
            if color == HELMET {
                "Helmet".into()
            } else {
                format!("Paint {}", color + 1)
            },
        );
        ui.commands.spawn((
            Node {
                height: ui.p(20.),
                width: percent(100),
                border_radius: BorderRadius::all(ui.p(4.)),
                ..default()
            },
            BackgroundColor(Color::srgb_u8(rgb[0], rgb[1], rgb[2])),
            ChildOf(card),
        ));
        if color == HELMET {
            if driver.helmet_color.is_some() {
                ui.button(
                    card,
                    "Use paint 2",
                    Some(Action::EditProfile(EditAction::ClearHelmet)),
                    Tone::Quiet,
                );
            } else {
                ui.note(card, "Same as paint 2");
            }
        }
        let presets = ui.row(card, 6.);
        for rgb in [
            [215, 70, 70],
            [255, 120, 30],
            [245, 202, 64],
            [90, 180, 125],
            [44, 152, 220],
            [230, 235, 238],
        ] {
            ui.swatch(
                presets,
                rgb,
                Action::EditProfile(EditAction::Paint(color, rgb)),
            );
        }
        for (channel, value) in rgb.into_iter().enumerate() {
            channel_slider(ui, card, color, channel, value);
        }
    }
    if let Some(skill) = driver.skill {
        let card = ui.card(body);
        for (title, value, minus, plus) in [
            (
                "Fixed skill",
                skill,
                EditAction::Skill(-1),
                EditAction::Skill(1),
            ),
            (
                "Dynamic pace",
                driver.pace,
                EditAction::Pace(-1),
                EditAction::Pace(1),
            ),
            (
                "Consistency",
                driver.consistency,
                EditAction::Consistency(-1),
                EditAction::Consistency(1),
            ),
            (
                "Aggression",
                driver.aggression,
                EditAction::Aggression(-1),
                EditAction::Aggression(1),
            ),
        ] {
            let row = ui.row(card, 12.);
            let label = ui.text(row, title, 20., skin::TEXT);
            ui.grow(label);
            ui.stepper(
                row,
                &value.to_string(),
                Some(Action::EditProfile(minus)),
                Some(Action::EditProfile(plus)),
            );
        }
        ui.note(
            card,
            "GR2 only: consistency 10 = no mistakes, aggression 10 = boldest",
        );
    } else {
        let card = ui.card(body);
        ui.title(card, "Controls");
        ui.note(
            card,
            "Touch driving is automatic. You can also bind a connected keyboard or controller.",
        );
        for (i, title) in [
            "Accelerate",
            "Brake / reverse",
            "Steer left",
            "Steer right",
            "Recover",
        ]
        .iter()
        .enumerate()
        {
            let row = ui.row(card, 12.);
            let label = ui.text(row, *title, 20., skin::TEXT);
            ui.grow(label);
            let binding = if editor.capturing == Some(i) {
                "Press a button..."
            } else if i == 4 {
                driver.recovery_binding.as_deref().unwrap_or("Unbound")
            } else {
                &driver.bindings[i]
            };
            ui.button(
                row,
                binding,
                Some(Action::EditProfile(EditAction::Binding(i))),
                Tone::Secondary,
            );
        }
        let row = ui.row(card, 8.);
        ui.button(
            row,
            "Restore defaults",
            Some(Action::EditProfile(EditAction::DefaultBindings)),
            Tone::Quiet,
        );
        ui.button(
            row,
            "Assign controller",
            Some(Action::EditProfile(EditAction::GamepadBindings)),
            Tone::Quiet,
        );
    }
    ui.text(body, &editor.status, 17., skin::DANGER);
    if editor.existing {
        ui.button(
            footer,
            "Delete",
            Some(Action::EditProfile(EditAction::Delete)),
            Tone::Danger,
        );
    }
    let spacer = ui.column(footer, 0.);
    ui.grow(spacer);
    ui.button(
        footer,
        "Cancel",
        Some(Action::EditProfile(EditAction::Cancel)),
        Tone::Secondary,
    );
    ui.button(
        footer,
        "Save profile",
        Some(Action::EditProfile(EditAction::Save)),
        Tone::Primary,
    );
}

/// One paint channel: a bar the finger drags, as the desktop slider, with
/// buttons for single steps.
fn channel_slider(
    ui: &mut reverserally_core::touch_ui::Ui,
    card: Entity,
    color: usize,
    channel: usize,
    value: u8,
) {
    use reverserally_core::touch_ui::{self as skin, Tone};
    let row = ui.row(card, 8.);
    let label = ui.text(row, ["R", "G", "B"][channel], 18., skin::MUTED);
    ui.commands
        .entity(label)
        .entry::<Node>()
        .and_modify(|mut node| node.flex_shrink = 0.);
    ui.button(
        row,
        "-",
        Some(Action::EditProfile(EditAction::Color(color, channel, -1))),
        Tone::Secondary,
    );
    let slider = ui
        .commands
        .spawn((
            Button,
            skin::DragControl,
            ColorSlider(color, channel),
            RelativeCursorPosition::default(),
            Node {
                height: ui.p(48.),
                border_radius: BorderRadius::all(ui.p(8.)),
                overflow: Overflow::clip(),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(skin::RAISED),
            ChildOf(row),
        ))
        .id();
    ui.grow(slider);
    let tint = [[150, 58, 58], [52, 128, 74], [48, 96, 170]][channel];
    ui.commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            width: percent(f32::from(value) / 255. * 100.),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::srgb_u8(tint[0], tint[1], tint[2])),
        ChildOf(slider),
    ));
    ui.text(slider, value.to_string(), 20., skin::TEXT);
    ui.button(
        row,
        "+",
        Some(Action::EditProfile(EditAction::Color(color, channel, 1))),
        Tone::Secondary,
    );
}
