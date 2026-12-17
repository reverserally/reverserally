//! Mobile presentation of the shared editor state and actions.
use super::*;

/// The narrowest profile entry in the list, logical pixels.
const ENTRY_COLUMN: f32 = 300.;
/// The selected profile's pane beside the list, logical pixels.
const DETAILS_WIDTH: f32 = 200.;

pub fn draw(ui: &mut reverserally_core::touch_ui::Ui, root: Entity, menu: &Menu) {
    use reverserally_core::touch_ui::{self as skin, Tone};
    let picker = menu.modals.driver_picker.as_ref().unwrap();
    let (body, footer) = ui.screen(
        root,
        if picker.mode == Mode::Profiles {
            "Driver profiles"
        } else {
            "Add driver"
        },
        "",
        Some(Action::CloseDriverPicker),
    );
    let full = menu.roster.len() >= menu.driver_limit();
    ui.text(
        footer,
        if full {
            format!("Race full ({}/{})", menu.roster.len(), menu.driver_limit())
        } else {
            format!("In race: {} / {}", menu.roster.len(), menu.driver_limit())
        },
        17.,
        if full { skin::DANGER } else { skin::MUTED },
    );
    let spacer = ui.column(footer, 0.);
    ui.grow(spacer);
    let entries = picker.entries(menu);
    ui.button(
        footer,
        "Add all",
        entries
            .iter()
            .any(|&i| addable(menu, i))
            .then_some(Action::AddListedDrivers),
        Tone::Secondary,
    );
    ui.button(
        footer,
        "New profile",
        Some(Action::NewPickerProfile),
        Tone::Primary,
    );
    // The list scrolls beside the selected profile's pane; the body itself
    // stays put.
    ui.commands.entity(body).remove::<ScrollPosition>();
    ui.commands
        .entity(body)
        .entry::<Node>()
        .and_modify(|mut node| node.overflow = Overflow::clip());
    let columns = ui.row(body, 12.);
    ui.commands
        .entity(columns)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.flex_grow = 1.;
            node.flex_shrink = 1.;
            node.min_height = px(0);
            node.align_items = AlignItems::Stretch;
        });
    let list = ui.column(columns, 8.);
    ui.grow(list);
    crate::menu::touch::scroll(ui.commands, list, "driver-picker");
    ui.commands
        .entity(list)
        .insert(ScrollPosition::default())
        .entry::<Node>()
        .and_modify(|mut node| {
            node.min_height = px(0);
            node.overflow = Overflow::scroll_y();
        });
    let filters = ui.wrap(list, 8.);
    for (kind, name) in [(Kind::Human, "Human"), (Kind::Ai, "AI")] {
        ui.button(
            filters,
            name,
            Some(Action::DriverPickerKind(Some(kind))),
            if picker.filter == Some(kind) {
                Tone::Selected
            } else {
                Tone::Secondary
            },
        );
    }
    if !folders(menu).is_empty() {
        // Each tap steps to the next folder, after the last back to all.
        ui.button(
            filters,
            folder_label(picker.folder.as_deref()),
            Some(Action::DriverPickerFolder(1)),
            if picker.folder.is_some() {
                Tone::Selected
            } else {
                Tone::Secondary
            },
        );
    }
    let current = picker
        .profile
        .and_then(|i| entries.iter().position(|&p| p == i))
        .unwrap_or(0);
    let grid = ui.grid(list, ENTRY_COLUMN, 8.);
    for &i in entries.iter().skip(current / ROWS * ROWS).take(ROWS) {
        let driver = &menu.drivers[i];
        let row = ui.row(grid, 6.);
        let entry = ui.choice(
            row,
            &driver.name,
            &match (driver.controller == "ai", driver.folder.as_str()) {
                (true, "") => "AI driver".to_owned(),
                (false, "") => "Human driver".to_owned(),
                (true, folder) => format!("AI · {folder}"),
                (false, folder) => format!("Human · {folder}"),
            },
            Some(Action::PickDriver(i)),
            picker.profile == Some(i),
        );
        ui.grow(entry);
        let racing = menu.roster.contains(&i);
        let add = ui.button(
            row,
            if racing { "In race" } else { "Add" },
            addable(menu, i).then_some(Action::AddDriverProfile(i)),
            Tone::Secondary,
        );
        // Both labels take the same width so the list lines up.
        let width = ui.p(96.);
        ui.commands
            .entity(add)
            .entry::<Node>()
            .and_modify(move |mut node| {
                node.width = width;
                node.align_self = AlignSelf::Stretch;
            });
    }
    if entries.is_empty() {
        ui.text(
            list,
            "No available profiles in this category.",
            18.,
            skin::MUTED,
        );
    }
    crate::menu::touch::pager(
        ui,
        list,
        current / ROWS,
        entries.len(),
        ROWS,
        Action::DriverPickerPage,
    );
    details(
        ui,
        columns,
        menu,
        picker.profile.filter(|i| entries.contains(i)),
    );
}

/// The selected profile's car and ratings, as the desktop browser shows
/// them, with what can be done to it.
fn details(
    ui: &mut reverserally_core::touch_ui::Ui,
    parent: Entity,
    menu: &Menu,
    profile: Option<usize>,
) {
    use reverserally_core::touch_ui::{self as skin, Tone};
    let card = ui.card(parent);
    let width = ui.p(DETAILS_WIDTH);
    let padding = UiRect::all(ui.p(10.));
    ui.commands
        .entity(card)
        .insert(ScrollPosition::default())
        .entry::<Node>()
        .and_modify(move |mut node| {
            node.width = width;
            node.min_width = width;
            node.flex_shrink = 0.;
            node.padding = padding;
            node.row_gap = px(0);
            node.overflow = Overflow::scroll_y();
        });
    crate::menu::touch::scroll(ui.commands, card, "driver-picker-details");
    let facts = ui.column(card, 4.);
    let Some(i) = profile else {
        ui.note(facts, "Tap a driver to see their car and ratings.");
        return;
    };
    let driver = &menu.drivers[i];
    if let Some(image) = &menu.modals.car_preview_image {
        crate::menu::touch::image(ui, facts, image, 80.);
    }
    ui.text(facts, &driver.name, 22., skin::TEXT);
    let car = menu
        .catalog
        .cars
        .iter()
        .find(|c| c.path == driver.car && c.index == driver.car_index)
        .map_or("Choose a car after adding", |c| c.name.as_str());
    ui.note(facts, car);
    if driver.controller == "ai" {
        let skill = driver.skill.map_or(0, |skill| {
            if menu.dynamic_skills() {
                driver.pace
            } else {
                skill
            }
        });
        let pace = if menu.dynamic_skills() {
            "Pace"
        } else {
            "Skill"
        };
        for line in [
            format!("{pace} {skill}"),
            format!("Consistency {}", driver.consistency),
            format!("Aggression {}", driver.aggression),
        ] {
            ui.text(facts, line, 18., skin::TEXT);
        }
    } else {
        ui.text(facts, "Human driver", 18., skin::TEXT);
    }
    if menu.modals.car_preview_image.is_none() && !menu.modals.car_preview_notice.is_empty() {
        ui.note(facts, &menu.modals.car_preview_notice);
    }
    let spacer = ui.column(card, 0.);
    let gap = ui.p(10.);
    ui.commands
        .entity(spacer)
        .entry::<Node>()
        .and_modify(move |mut node| {
            node.flex_grow = 1.;
            node.min_height = gap;
        });
    let edit = ui.button(
        card,
        "Edit",
        Some(Action::EditPickedProfile),
        Tone::Secondary,
    );
    let stats = ui.button(
        card,
        "Stats",
        Some(Action::ShowPickedDriverInfo),
        Tone::Secondary,
    );
    ui.split(card, vec![edit, stats]);
}
