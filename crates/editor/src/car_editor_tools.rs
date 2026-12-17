//! Left panel in Edit view: the pack's cars, the layer being edited, the
//! tools that decide what a click in the views does, and the paint palette.
use super::{CarEditor, Tool, color32, meter};
use anyhow::Context;
use bevy_egui::egui::{self, Color32, RichText, Vec2};
use reverserally_editor_core::car_editor::{Car, Layer, problems, record};

/// Palette entries offered for painting, as in the classic editor: the
/// first 192 colours and the 16 at 240–255.
const PAINTABLE: std::ops::Range<usize> = 0..192;
const PAINTABLE_HIGH: std::ops::Range<usize> = 240..256;

/// Tool list entries: tool, label, shortcut and what a click does.
const TOOLS: [(Tool, &str, &str, &str); 4] = [
    (
        Tool::Select,
        "Select & move",
        "V",
        "Click a vertex, face, wheel or the head to select it; Shift+click adds. \
         Drag a selection to move it (hold Ctrl to move only horizontally or \
         vertically), or drag empty space to select a box. \
         Right-click for more commands.",
    ),
    (
        Tool::Draw,
        "Draw triangle",
        "T",
        "Click three corners. Clicking a vertex uses it, in any view; clicking \
         empty space in a 2D view adds a vertex there, at the depth of the previous \
         corner (or of the selection). Move new vertices in another view to set \
         their depth.",
    ),
    (
        Tool::Split,
        "Add vertex on edge",
        "E",
        "Click an edge to add a vertex at its middle. The faces on both sides are \
         split in two, so the shape is unchanged until you move the new vertex.",
    ),
    (
        Tool::Paint,
        "Paint faces",
        "B",
        "Pick a colour below, then click or drag over faces in the 2D or 3D views.",
    ),
];

pub fn show(ui: &mut egui::Ui, e: &mut CarEditor) {
    cars(ui, e);
    section(ui, "Editing");
    layer(ui, e);
    section(ui, "Tool");
    tools(ui, e);
    if matches!(e.layer, Layer::Body | Layer::Hd) && !e.read_only_hd_layer() {
        section(ui, "Colour");
        paint(ui, e);
    }
    ui.add_space(6.);
    egui::CollapsingHeader::new("View options")
        .default_open(false)
        .show(ui, |ui| {
            ui.add(egui::Slider::new(&mut e.fill_opacity, 0.0..=1.0).text("Face opacity"));
            ui.checkbox(&mut e.show_reference, "Outline the other layer")
                .on_hover_text("The shadow while editing the body, otherwise the SD body");
            ui.checkbox(&mut e.show_hitbox, "Show collision box");
            if ui
                .button("Fit views to car")
                .on_hover_text("Also: double-click empty space in a 2D view")
                .clicked()
            {
                e.ortho = [None; 3];
            }
        });
}

/// A small heading with a rule, separating panel sections.
pub fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(8.);
    ui.horizontal(|ui| {
        ui.label(RichText::new(title.to_uppercase()).small().strong().weak());
        ui.add(egui::Separator::default().horizontal());
    });
}

fn cars(ui: &mut egui::Ui, e: &mut CarEditor) {
    let Some(doc) = e.document() else { return };
    let rows: Vec<(u64, String, bool)> = doc
        .cars
        .iter()
        .map(|c| (c.id, c.name(), c.hd.is_some()))
        .collect();
    let errors: std::collections::BTreeSet<u64> = e
        .problems
        .iter()
        .flat_map(|p| &p.list)
        .filter(|p| p.severity == problems::Severity::Error)
        .filter_map(|p| p.car)
        .collect();
    ui.horizontal(|ui| {
        ui.label(RichText::new("CARS").small().strong().weak());
        let file = e.path.as_ref().map_or("unsaved pack".into(), |p| {
            p.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
        ui.add(egui::Label::new(RichText::new(file).small().weak()).truncate());
    });
    egui::ScrollArea::vertical()
        .id_salt("car_list")
        .max_height(170.)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for (i, (id, name, hd)) in rows.iter().enumerate() {
                let mut text = RichText::new(format!("{:>2}. {}", i + 1, name.trim()));
                if errors.contains(id) {
                    text = text.color(Color32::from_rgb(235, 95, 85));
                }
                let response = ui.add_sized(
                    [ui.available_width(), 18.],
                    egui::Button::selectable(*id == e.car, text).right_text(if *hd {
                        RichText::new("HD").small().weak()
                    } else {
                        RichText::new("")
                    }),
                );
                if errors.contains(id) {
                    response
                        .clone()
                        .on_hover_text("Has problems that block saving");
                }
                if response.clicked() {
                    e.select_car(*id);
                }
            }
        });
    ui.horizontal(|ui| {
        if ui
            .button("+ New")
            .on_hover_text("Add a blank car after this one")
            .clicked()
        {
            let at = e
                .document()
                .and_then(|d| d.index_of(e.car))
                .map_or(0, |i| i + 1);
            let name = format!("Car {}", rows.len() + 1);
            if let Some(id) = e.edit(|d, _, _, _| {
                let car = Car::new(record::blank(&name)?);
                let id = car.id;
                d.insert_cars(at, vec![car])?;
                Ok(id)
            }) {
                e.select_car(id);
            }
        }
        if ui
            .button("Copy")
            .on_hover_text("Duplicate this car after it")
            .clicked()
        {
            let at = e
                .document()
                .and_then(|d| d.index_of(e.car))
                .map_or(0, |i| i + 1);
            if let Some(id) = e.edit(|d, _, id, _| {
                let copy = d.car(id).context("No car")?.duplicate();
                let new = copy.id;
                d.insert_cars(at, vec![copy])?;
                Ok(new)
            }) {
                e.select_car(id);
            }
        }
        if ui
            .add_enabled(rows.len() > 1, egui::Button::new("Delete"))
            .on_hover_text("Remove this car from the pack")
            .on_disabled_hover_text("A pack needs at least one car")
            .clicked()
        {
            e.edit(|d, _, id, _| d.delete_cars(&[id]));
        }
        let index = rows.iter().position(|r| r.0 == e.car).unwrap_or(0);
        if ui
            .add_enabled(index > 0, egui::Button::new("⏶"))
            .on_hover_text("Move up")
            .clicked()
        {
            e.edit(|d, _, id, _| {
                let i = d.index_of(id).context("No car")?;
                let before = i.checked_sub(1).map(|j| d.cars[j].id);
                if before.is_some() {
                    d.move_cars(&[id], before);
                }
                Ok(())
            });
        }
        if ui
            .add_enabled(index + 1 < rows.len(), egui::Button::new("⏷"))
            .on_hover_text("Move down")
            .clicked()
        {
            e.edit(|d, _, id, _| {
                let i = d.index_of(id).context("No car")?;
                let before = d.cars.get(i + 2).map(|c| c.id);
                if i + 1 < d.cars.len() {
                    d.move_cars(&[id], before);
                }
                Ok(())
            });
        }
    });
}

fn layer(ui: &mut egui::Ui, e: &mut CarEditor) {
    let has_hd = e.current().is_some_and(|c| c.hd.is_some());
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 2. * ui.spacing().item_spacing.x) / 3.;
        for (layer, label, key, about) in [
            (
                Layer::Body,
                "Body",
                "1",
                "The SD body: what GR1 and SD graphics draw. At most 30 vertices and 40 triangles.",
            ),
            (
                Layer::Shadow,
                "Shadow",
                "2",
                "The ground shadow outline. Drawn from above; it has no colours.",
            ),
            (
                Layer::Hd,
                "HD body",
                "3",
                "The optional HD body that HD graphics draw instead of the SD body.",
            ),
        ] {
            let button =
                egui::Button::selectable(e.layer == layer, label).min_size(Vec2::new(width, 24.));
            if layer == Layer::Hd && !has_hd {
                // Without an HD body, offer the ways to get one.
                let (response, _) =
                    egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
                        ui.set_width(250.);
                        ui.label("This car has no HD body yet.");
                        ui.label(
                            RichText::new(format!(
                                "HD graphics draw an HD body instead of the SD body. It holds \
                                 up to {} triangles.",
                                Layer::Hd.limits().1
                            ))
                            .small()
                            .weak(),
                        );
                        let sd_body = e
                            .current()
                            .is_some_and(|c| !record::body(&c.record).triangles.is_empty());
                        if ui
                            .add_enabled(sd_body, egui::Button::new("Create from SD body"))
                            .on_hover_text("Start from a copy of the SD body and add detail")
                            .on_disabled_hover_text("Draw an SD body first")
                            .clicked()
                        {
                            ui.close();
                            e.create_hd();
                        }
                        if ui
                            .button("Attach GLB…")
                            .on_hover_text("Use a model made in Blender or another tool")
                            .clicked()
                        {
                            ui.close();
                            e.import_glb();
                        }
                    });
                response.on_hover_text(format!("{about} Click to create one. ({key})"));
                continue;
            }
            if ui
                .add(button)
                .on_hover_text(format!("{about} ({key})"))
                .clicked()
            {
                e.set_layer(layer);
            }
        }
    });
    let Some(car) = e.current() else { return };
    let usage = problems::usage(car);
    let rows: Vec<&str> = match e.layer {
        Layer::Body => vec!["SD vertices", "SD triangles"],
        Layer::Shadow => vec!["Shadow vertices (physics)", "Shadow triangles"],
        Layer::Hd => vec!["HD triangles"],
    };
    let width = ui.available_width();
    for row in rows {
        if let Some(u) = usage.iter().find(|u| u.label == row) {
            let label = u.label.replace("SD ", "").replace(" (physics)", "");
            meter(ui, &capitalize(&label), u.used, u.limit, width);
        }
    }
    let note = match e.layer {
        Layer::Shadow => Some("The physics accepts at most 10 shadow vertices."),
        Layer::Hd => car.hd_read_only_reason().or(Some(
            "Wheels, head and shadow always come from the SD record.",
        )),
        Layer::Body => None,
    };
    if let Some(note) = note {
        ui.label(RichText::new(note).small().weak());
    }
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

fn tools(ui: &mut egui::Ui, e: &mut CarEditor) {
    let width = ui.available_width();
    for (tool, label, key, about) in TOOLS {
        let unavailable = e.tool_unavailable(tool);
        let response = ui
            .add_enabled(
                unavailable.is_none(),
                egui::Button::selectable(e.tool.base() == tool, label)
                    .shortcut_text(key)
                    .min_size(Vec2::new(width, 24.)),
            )
            .on_hover_text(about)
            .on_disabled_hover_text(unavailable.unwrap_or_default());
        if response.clicked() {
            e.set_tool(tool);
        }
    }
    ui.add_space(4.);
    ui.checkbox(&mut e.mirror, "Mirror X  (M)").on_hover_text(
        "Work on both sides at once: moving, nudging, drawing and adding vertices \
         also change the X-mirrored vertices, faces and wheels.",
    );
    ui.add_space(4.);
    let about = TOOLS
        .iter()
        .find(|t| t.0 == e.tool.base())
        .map_or("", |t| t.3);
    egui::Frame::group(ui.style())
        .fill(ui.visuals().faint_bg_color)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            match e.tool {
                Tool::Retarget { .. } => {
                    ui.label("Click the vertex this corner should use instead. Esc cancels.");
                }
                Tool::Mirror { from } => {
                    ui.label(format!(
                        "Click a vertex: vertex {} moves to its X mirror. Esc cancels.",
                        from + 1
                    ));
                }
                _ => {
                    ui.label(about);
                }
            }
            if e.tool == Tool::Draw && !e.draft.is_empty() {
                ui.horizontal(|ui| {
                    ui.strong(format!("{} of 3 corners", e.draft.len()));
                    if ui
                        .small_button("Undo corner")
                        .on_hover_text("Backspace")
                        .clicked()
                    {
                        e.draft.pop();
                    }
                    if ui.small_button("Cancel").on_hover_text("Esc").clicked() {
                        e.draft.clear();
                    }
                });
            }
            if e.mesh().is_some_and(|m| m.triangles.is_empty()) && e.tool == Tool::Select {
                ui.colored_label(
                    Color32::from_rgb(250, 215, 110),
                    "This layer is empty. Choose Draw triangle and click three points.",
                );
            }
        });
}

fn paint(ui: &mut egui::Ui, e: &mut CarEditor) {
    let palette = e.display_palette();
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, 2., color32(palette[usize::from(e.color)]));
        ui.label(paint_name(e.color));
    });
    let chosen = palette_grid(ui, "car_palette", &palette, Some(e.color));
    let selected = e.sel.triangle_list();
    ui.label(
        RichText::new(if e.tool == Tool::Paint {
            "Click or drag over faces to paint them."
        } else if selected.is_empty() {
            "Choose a colour, then paint faces with the Paint tool."
        } else {
            "Clicking a colour also paints the selected faces."
        })
        .small()
        .weak(),
    );
    if let Some(color) = chosen {
        e.color = color;
        if e.tool.base() == Tool::Select {
            e.paint_triangles(&selected);
        }
    }
    ui.horizontal(|ui| {
        ui.label("Driver colours");
        for i in 0..2 {
            let mut c = e.colors[i];
            if ui.color_edit_button_srgb(&mut c).changed() {
                e.colors[i] = c;
            }
        }
    })
    .response
    .on_hover_text("Preview only: colours 0–7 follow each driver's chosen colours");
}

/// The paintable palette entries as a grid of swatches, `current` outlined.
/// Returns the clicked colour.
pub fn palette_grid(
    ui: &mut egui::Ui,
    id: &str,
    palette: &[[u8; 3]],
    current: Option<u8>,
) -> Option<u8> {
    let size = 13.;
    let per_row = ((ui.available_width() / (size + 1.)) as usize).max(8);
    let entries: Vec<usize> = PAINTABLE.chain(PAINTABLE_HIGH).collect();
    let mut chosen = None;
    egui::Grid::new(id)
        .spacing(Vec2::splat(1.))
        .min_col_width(size)
        .show(ui, |ui| {
            for (n, &i) in entries.iter().enumerate() {
                let (rect, r) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
                ui.painter().rect_filled(rect, 1., color32(palette[i]));
                if current == Some(i as u8) {
                    ui.painter().rect_stroke(
                        rect,
                        1.,
                        egui::Stroke::new(2., Color32::WHITE),
                        egui::StrokeKind::Inside,
                    );
                }
                if r.on_hover_text(paint_name(i as u8)).clicked() {
                    chosen = Some(i as u8);
                }
                if (n + 1) % per_row == 0 {
                    ui.end_row();
                }
            }
        });
    chosen
}

/// GeneRally's slot names. Simple and Smooth show slot 0 as the driver colour
/// and slots 1–2 as its light shade; Classic lifts faces facing the camera.
pub fn paint_name(i: u8) -> String {
    match i {
        0 => "0 · driver colour".into(),
        1 | 2 => format!("{i} · driver colour, light"),
        3 => "3 · driver colour, water tint".into(),
        4 => "4 · second driver colour (head)".into(),
        5 | 6 => format!("{i} · second colour, light"),
        7 => "7 · second colour, water tint".into(),
        _ => format!("Colour {i}"),
    }
}
