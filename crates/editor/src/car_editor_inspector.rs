//! Right panel: tabs for the current selection, the car (name, wheels, head,
//! collision box, HD model), its handling values and the handling lab.
use super::{CarEditor, Extra, Tab, Tool, View, color32, lab, tools, views};
use anyhow::Context;
use bevy_egui::egui::{self, Color32, RichText, Vec2};
use reverserally_editor_core::{
    car_editor::{self as model, Car, Hd, Layer, Mesh, record, snap},
    track_editor::Document as Track,
};
use reverserally_engine::assets::car_hd::{
    HeadStyle, Light, MAX_WHEEL_RADIUS, RimStyle, WheelRim, WheelStyle,
};
use std::path::Path;

const WARNING: Color32 = Color32::from_rgb(235, 185, 80);
const ERROR: Color32 = Color32::from_rgb(235, 95, 85);

pub fn show(ui: &mut egui::Ui, e: &mut CarEditor, open_track: Option<(&Track, Option<&Path>)>) {
    let mut tabs = vec![(Tab::Car, "Car"), (Tab::Handling, "Handling")];
    if e.view == View::Edit {
        tabs.insert(0, (Tab::Selection, "Selection"));
    }
    let shown = if e.view != View::Edit && e.tab == Tab::Selection {
        Tab::Car
    } else {
        e.tab
    };
    ui.add_space(6.);
    ui.horizontal(|ui| {
        let spacing = ui.spacing().item_spacing.x;
        let width = (ui.available_width() - spacing * (tabs.len() - 1) as f32) / tabs.len() as f32;
        for (tab, label) in tabs {
            if ui
                .add(egui::Button::selectable(shown == tab, label).min_size(Vec2::new(width, 26.)))
                .clicked()
            {
                e.tab = tab;
            }
        }
    });
    ui.separator();
    // The typed-triangle preview shows only while its form does.
    e.typed.open = false;
    egui::ScrollArea::vertical()
        .id_salt(("car_properties", shown as u8))
        .auto_shrink([false, false])
        .show(ui, |ui| match shown {
            Tab::Selection => selection(ui, e),
            Tab::Car => car(ui, e),
            Tab::Handling => {
                handling(ui, e);
                lab::panel(ui, e, open_track);
            }
        });
}

/// A scrubbable number; one undo step per drag or typed edit.
fn number(
    ui: &mut egui::Ui,
    e: &mut CarEditor,
    value: f32,
    speed: f64,
    apply: impl FnOnce(&mut Car, f32) -> anyhow::Result<()>,
) -> egui::Response {
    let mut v = value;
    let r = ui.add(
        egui::DragValue::new(&mut v)
            .speed(speed)
            .max_decimals(3)
            .min_decimals(1),
    );
    if r.drag_started() || r.gained_focus() {
        e.begin_gesture();
    }
    if r.changed() && v.is_finite() && v.to_bits() != value.to_bits() {
        e.live(|car| apply(car, v));
    }
    if r.drag_stopped() || r.lost_focus() {
        e.finish_gesture();
    }
    r
}

fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).small().weak());
}

// Selection tab.

fn selection(ui: &mut egui::Ui, e: &mut CarEditor) {
    selected(ui, e);
    if e.mesh().is_some() && !e.read_only_hd_layer() {
        ui.add_space(10.);
        typed_triangle(ui, e);
    }
}

fn selected(ui: &mut egui::Ui, e: &mut CarEditor) {
    let Some(mesh) = e.mesh() else {
        hint(ui, "This car has no HD body.");
        return;
    };
    let triangles = e.sel.triangle_list();
    let vertices: Vec<u32> = e.sel.vertices.iter().copied().collect();
    let extras: Vec<Extra> = e.sel.extras.iter().copied().collect();
    if triangles.is_empty() && vertices.is_empty() && extras.is_empty() {
        return nothing_selected(ui, e, &mesh);
    }
    for extra in extras {
        match extra {
            Extra::Wheel(i) => {
                tools::section(ui, &format!("{} wheel", record::WHEELS[i]));
                egui::Grid::new(("selected_wheel", i))
                    .num_columns(4)
                    .spacing(Vec2::new(6., 3.))
                    .show(ui, |ui| {
                        for h in ["X", "Y", "Z", "Radius"] {
                            ui.weak(h);
                        }
                        ui.end_row();
                        wheel_fields(ui, e, i);
                        ui.end_row();
                    });
                if e.mirror {
                    hint(
                        ui,
                        &format!(
                            "Mirror X keeps the {} wheel matched.",
                            record::WHEELS[record::wheel_pair(i)].to_lowercase()
                        ),
                    );
                }
            }
            Extra::Head => {
                tools::section(ui, "Driver head");
                head_fields(ui, e);
            }
        }
    }
    if !triangles.is_empty() {
        triangle_section(ui, e, &mesh, &triangles);
    }
    if !vertices.is_empty() && !e.read_only_hd_layer() {
        // Clicking a face selects its corners too; show them as its corners.
        let corners: std::collections::BTreeSet<u32> = triangles
            .iter()
            .filter_map(|&t| mesh.triangles.get(t))
            .flat_map(|t| t.v)
            .collect();
        let of_faces = !triangles.is_empty() && corners == e.sel.vertices;
        vertex_section(ui, e, &mesh, &vertices, of_faces);
    }
    ui.add_space(10.);
    if ui.button("Clear selection").on_hover_text("Esc").clicked() {
        e.sel.clear();
    }
}

fn nothing_selected(ui: &mut egui::Ui, e: &mut CarEditor, mesh: &Mesh) {
    if e.layer == Layer::Hd
        && let Some(car) = e.current().cloned()
    {
        tools::section(ui, "HD wheels");
        hd_wheels(ui, e, &car);
    }
    tools::section(ui, "Nothing selected");
    if e.read_only_hd_layer() {
        ui.label("Click faces in the views to assign polygon lights.");
        return;
    }
    ui.label("With Select & move (V), click in a view:");
    for line in [
        "a vertex dot to move it or type its position,",
        "a face to recolour, flip, reorder or delete it,",
        "a wheel or the driver's head to place it (Body layer).",
    ] {
        ui.horizontal_wrapped(|ui| {
            ui.label("•");
            ui.label(line);
        });
    }
    hint(
        ui,
        "Shift+click adds to the selection. Drag on empty space to select a box.",
    );
    ui.add_space(6.);
    if mesh.triangles.is_empty() {
        ui.colored_label(
            WARNING,
            "This layer is empty. Use Draw triangle (T) and click three points.",
        );
        if ui.button("Draw triangle").clicked() {
            e.set_tool(Tool::Draw);
        }
    } else if ui
        .button("Select all vertices")
        .on_hover_text("Shift+A")
        .clicked()
    {
        views::select_all(e);
    }
    if e.layer == Layer::Body
        && let Some(car) = e.current()
        && car.hd.is_none()
        && !mesh.triangles.is_empty()
    {
        tools::section(ui, "More detail");
        hint(
            ui,
            &format!(
                "The SD body holds at most {} triangles. An HD body starts as a copy of it, \
                 holds up to {}, and HD graphics draw it instead.",
                Layer::Body.limits().1,
                Layer::Hd.limits().1
            ),
        );
        if ui.button("Create HD body from SD body").clicked() {
            e.create_hd();
        }
    }
}

/// Add a triangle from typed corners: points in metres or existing vertices.
fn typed_triangle(ui: &mut egui::Ui, e: &mut CarEditor) {
    let Some(mesh) = e.mesh() else { return };
    let response = egui::CollapsingHeader::new("Add a triangle by coordinates")
        .id_salt("typed_triangle")
        .show(ui, |ui| {
            hint(
                ui,
                "Type each corner's position in metres (+X is the car's right, Y up, \
                 +Z the nose), or use an existing vertex. The views outline the result.",
            );
            for i in 0..3 {
                typed_corner(ui, e, &mesh, i);
            }
            let selected: Vec<u32> = e.sel.vertices.iter().copied().collect();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        (1..=3).contains(&selected.len()),
                        egui::Button::new("Use selected vertices"),
                    )
                    .on_hover_text("Fill the corners from the selected vertices, in number order")
                    .on_disabled_hover_text("Select one to three vertices")
                    .clicked()
                {
                    for (i, &v) in selected.iter().enumerate() {
                        e.typed.vertex[i] = Some(v);
                    }
                    e.typed.sync(Some(&mesh));
                }
                if ui
                    .button("Add triangle")
                    .on_hover_text(
                        "The face turns away from the middle of the body; Flip (F) turns it \
                         round. With Mirror X, the mirrored face is added too.",
                    )
                    .clicked()
                {
                    views::add_typed_triangle(e);
                }
            });
        });
    e.typed.open = response.openness > 0.;
}

fn typed_corner(ui: &mut egui::Ui, e: &mut CarEditor, mesh: &Mesh, i: usize) {
    ui.horizontal(|ui| {
        ui.strong(["A", "B", "C"][i]);
        let is_vertex = e.typed.vertex[i].is_some();
        if ui
            .add(egui::Button::selectable(!is_vertex, "Point"))
            .on_hover_text("Type a position; a new vertex is made there unless one exists")
            .clicked()
        {
            e.typed.vertex[i] = None;
        }
        if ui
            .add_enabled(
                !mesh.vertices.is_empty(),
                egui::Button::selectable(is_vertex, "Vertex"),
            )
            .on_hover_text("Use an existing vertex, starting with the one nearest the point")
            .clicked()
            && !is_vertex
        {
            e.typed.vertex[i] = nearest_vertex(mesh, e.typed.point[i]);
            e.typed.sync(Some(mesh));
        }
        if let Some(v) = e.typed.vertex[i] {
            let mut number = v + 1;
            if ui
                .add(egui::DragValue::new(&mut number).range(1..=mesh.vertices.len().max(1)))
                .on_hover_text("Vertex number")
                .changed()
            {
                e.typed.vertex[i] = Some(number.saturating_sub(1));
                e.typed.sync(Some(mesh));
            }
        }
    });
    if e.typed.vertex[i].is_none() {
        ui.horizontal(|ui| {
            ui.add_space(16.);
            for (axis, name) in ["X", "Y", "Z"].iter().enumerate() {
                ui.label(*name);
                let value = &mut e.typed.point[i][axis];
                if ui
                    .add(
                        egui::DragValue::new(value)
                            .speed(0.005)
                            .max_decimals(3)
                            .min_decimals(2),
                    )
                    .lost_focus()
                    || !value.is_finite()
                {
                    *value = if value.is_finite() { snap(*value) } else { 0. };
                }
            }
        });
    }
}

fn nearest_vertex(mesh: &Mesh, p: [f32; 3]) -> Option<u32> {
    let d = |q: &[f32; 3]| (0..3).map(|k| (q[k] - p[k]).powi(2)).sum::<f32>();
    (0..mesh.vertices.len())
        .min_by(|&a, &b| d(&mesh.vertices[a]).total_cmp(&d(&mesh.vertices[b])))
        .map(|i| i as u32)
}

fn triangle_section(ui: &mut egui::Ui, e: &mut CarEditor, mesh: &Mesh, triangles: &[usize]) {
    let single = (triangles.len() == 1).then(|| triangles[0]);
    tools::section(
        ui,
        &match single {
            Some(t) => format!("Triangle {} of {}", t + 1, mesh.triangles.len()),
            None => format!("{} triangles", triangles.len()),
        },
    );
    if e.layer == Layer::Hd {
        polygon_lights(ui, e, mesh, triangles);
    }
    if e.read_only_hd_layer() {
        return;
    }
    if e.layer != Layer::Shadow {
        let colors: std::collections::BTreeSet<_> = triangles
            .iter()
            .filter_map(|&t| mesh.triangles.get(t).map(|t| t.color))
            .collect();
        let palette = e.display_palette();
        let single = (colors.len() == 1).then(|| *colors.first().unwrap());
        let mut chosen = None;
        ui.horizontal(|ui| {
            ui.label("Colour");
            let (fill, arrow) = match single {
                Some(c) => {
                    let fill = color32(c.rgb(&palette));
                    let luma =
                        3 * u32::from(fill.r()) + 6 * u32::from(fill.g()) + u32::from(fill.b());
                    let arrow = if luma > 1200 {
                        Color32::BLACK
                    } else {
                        Color32::WHITE
                    };
                    (fill, arrow)
                }
                None => (
                    ui.visuals().widgets.inactive.bg_fill,
                    ui.visuals().text_color(),
                ),
            };
            let swatch = egui::Button::new(RichText::new("⏷").color(arrow))
                .fill(fill)
                .min_size(Vec2::new(44., 20.));
            let (response, _) =
                egui::containers::menu::MenuButton::from_button(swatch).ui(ui, |ui| {
                    ui.set_width(224.);
                    ui.label("Paint the selected faces");
                    if let Some(c) = tools::palette_grid(
                        ui,
                        "car_face_palette",
                        &palette,
                        single.and_then(|c| c.palette()),
                    ) {
                        chosen = Some(c);
                        ui.close();
                    }
                });
            response.on_hover_text("Change the colour of the selected faces");
            ui.label(match single {
                Some(c) => c
                    .palette()
                    .map_or_else(|| format!("RGB {:?}", c.rgb(&palette)), tools::paint_name),
                None => format!("{} colours", colors.len()),
            });
        });
        if let Some(c) = chosen {
            // Later Draw and Paint use it too, as when picking in the left panel.
            e.color = c;
            e.paint_triangles(triangles);
        }
    }
    ui.horizontal(|ui| {
        if ui
            .button("Flip")
            .on_hover_text("Turn the faces to face the other way (F)")
            .clicked()
        {
            views::flip_selected(e);
        }
        if ui
            .button("Duplicate")
            .on_hover_text("Copy the faces onto the same corners (D)")
            .clicked()
        {
            views::duplicate_selected(e);
        }
        if ui
            .button("Delete")
            .on_hover_text("Delete the faces and any vertices left unused (Delete)")
            .clicked()
        {
            views::delete_selected(e);
        }
    });
    let Some(t) = single else { return };
    let corners = mesh.triangles[t].v;
    ui.horizontal(|ui| {
        ui.label("Corners").on_hover_text(
            "Vertex numbers of the three corners. Open one to unfold a new vertex from it \
             or to point it at another vertex.",
        );
        for (corner, &v) in corners.iter().enumerate() {
            ui.menu_button(format!("{}", v + 1), |ui| {
                if ui.button(format!("Select vertex {}", v + 1)).clicked() {
                    ui.close();
                    e.sel.clear();
                    e.sel.vertices.insert(v);
                }
                if ui
                    .button("Unfold a new vertex here  (N)")
                    .on_hover_text(
                        "Replace this corner with a new vertex mirrored across the opposite \
                         edge, so the triangle flips out beside its old position",
                    )
                    .clicked()
                {
                    ui.close();
                    views::unfold(e, t, corner);
                }
                if ui
                    .button("Use another vertex…  (C)")
                    .on_hover_text("Then click the vertex this corner should use")
                    .clicked()
                {
                    ui.close();
                    e.set_tool(Tool::Retarget {
                        triangle: t,
                        corner,
                    });
                }
            });
        }
    });
    if e.layer == Layer::Body {
        ui.horizontal(|ui| {
            ui.label("Draw order").on_hover_text(
                "GR1 and SD graphics draw triangles in order: later ones cover earlier ones",
            );
            if ui
                .add_enabled(t > 0, egui::Button::new("◀ Earlier"))
                .clicked()
            {
                move_triangle(e, t, true);
            }
            if ui
                .add_enabled(t + 1 < mesh.triangles.len(), egui::Button::new("Later ▶"))
                .clicked()
            {
                move_triangle(e, t, false);
            }
        });
        if ui
            .button("Sort all by height")
            .on_hover_text("Draw lower faces first, which suits most bodies")
            .clicked()
        {
            e.edit_mesh(|m, sel| {
                let map = m.autosort_by_height();
                sel.triangles = sel.triangles.iter().map(|&i| map[i]).collect();
                sel.active = sel.active.map(|i| map[i]);
                Ok(())
            });
        }
    }
}

fn move_triangle(e: &mut CarEditor, t: usize, earlier: bool) {
    e.edit_mesh(|m, sel| {
        sel.active = m.move_triangle(t, earlier).or(Some(t));
        sel.triangles = sel.active.into_iter().collect();
        Ok(())
    });
}

/// Position fields and, unless they are just the selected faces' corners,
/// vertex commands.
fn vertex_section(
    ui: &mut egui::Ui,
    e: &mut CarEditor,
    mesh: &Mesh,
    vertices: &[u32],
    of_faces: bool,
) {
    let single = (vertices.len() == 1).then(|| vertices[0]);
    let title = match single {
        _ if of_faces => "Corner positions".to_owned(),
        Some(v) => match mesh.mirror_of(v) {
            Some(p) => format!("Vertex {} · mirror {}", v + 1, p + 1),
            None => format!("Vertex {}", v + 1),
        },
        None => format!("{} vertices", vertices.len()),
    };
    tools::section(ui, &title);
    let points: Vec<[f32; 3]> = vertices
        .iter()
        .filter_map(|&v| mesh.vertices.get(v as usize).copied())
        .collect();
    if points.is_empty() {
        return;
    }
    let center: [f32; 3] = std::array::from_fn(|k| {
        let sum: f32 = points.iter().map(|p| p[k]).sum();
        sum / points.len() as f32
    });
    ui.horizontal(|ui| {
        for (axis, name) in ["X", "Y", "Z"].iter().enumerate() {
            ui.label(*name);
            let (layer, mirror, ids) = (e.layer, e.mirror, vertices.to_vec());
            let start = center[axis];
            number(ui, e, start, 0.005, move |car, v| {
                let mut m = car.mesh(layer).context("No mesh")?;
                let partners: Vec<(u32, u32)> = if mirror {
                    ids.iter()
                        .filter_map(|&i| m.mirror_of(i).map(|p| (i, p)))
                        .filter(|(_, p)| !ids.contains(p))
                        .collect()
                } else {
                    vec![]
                };
                let delta = v - start;
                for &i in &ids {
                    let p = m
                        .vertices
                        .get_mut(i as usize)
                        .context("Vertex no longer exists")?;
                    p[axis] = snap(p[axis] + delta);
                }
                for (i, p) in partners {
                    let [x, y, z] = m.vertices[i as usize];
                    m.vertices[p as usize] = [-x, y, z];
                }
                car.set_mesh(layer, &m)
            })
            .on_hover_text(if vertices.len() > 1 {
                "The selection's centre; changing it moves every selected vertex"
            } else {
                "Position in metres"
            });
        }
    });
    if of_faces {
        return;
    }
    ui.horizontal(|ui| {
        if ui
            .add_enabled(vertices.len() == 3, egui::Button::new("Make triangle"))
            .on_hover_text("Add a face through the three selected vertices (P)")
            .on_disabled_hover_text("Select exactly three vertices (Shift+click) to make a face")
            .clicked()
        {
            views::add_triangle(e);
        }
        if ui
            .add_enabled(single.is_some(), egui::Button::new("Mirror onto…"))
            .on_hover_text("Then click a vertex: this one moves to its X mirror (L)")
            .clicked()
        {
            views::start_mirror(e);
        }
        if ui
            .button("Delete")
            .on_hover_text("Delete the vertices and every face that uses them")
            .clicked()
        {
            views::delete_vertices(e);
        }
    });
}

fn polygon_lights(ui: &mut egui::Ui, e: &mut CarEditor, mesh: &Mesh, ids: &[usize]) {
    let first = ids
        .first()
        .and_then(|&i| mesh.triangles.get(i))
        .map(|t| t.light);
    let mixed = ids
        .iter()
        .any(|&i| mesh.triangles.get(i).map(|t| t.light) != first);
    let mut light = first.unwrap_or_default();
    egui::ComboBox::from_label("Polygon light")
        .selected_text(if mixed { "Mixed" } else { light.label() })
        .show_ui(ui, |ui| {
            for role in [Light::None, Light::Headlight, Light::BrakeLight] {
                if ui
                    .selectable_value(&mut light, role, role.label())
                    .clicked()
                {
                    let ids = ids.to_vec();
                    e.edit_car(|car| car.set_lights(&ids, role));
                }
            }
        })
        .response
        .on_hover_text("Marked faces glow as headlights or brake lights in a race");
}

// Car tab.

fn car(ui: &mut egui::Ui, e: &mut CarEditor) {
    let Some(car) = e.current().cloned() else {
        return;
    };
    tools::section(ui, "Name");
    name(ui, e, &car);
    tools::section(ui, "Wheels");
    wheels(ui, e);
    tools::section(ui, "Driver head");
    head_fields(ui, e);
    if matches!(car.hd, Some(Hd::Imported(_))) {
        hint(
            ui,
            "Changing the wheels or head detaches the imported HD GLB until you undo it or attach the GLB again.",
        );
    }
    tools::section(ui, "Collision box");
    hitbox(ui, e);
    tools::section(ui, "HD model");
    hd(ui, e, &car);
}

fn name(ui: &mut egui::Ui, e: &mut CarEditor, car: &Car) {
    let name = car.name();
    let id = ui.make_persistent_id(("car_name", e.car));
    let mut text = ui
        .data(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| name.clone());
    let r = ui.add(
        egui::TextEdit::singleline(&mut text)
            .desired_width(ui.available_width())
            .char_limit(record::MAX_NAME_CHARS)
            .hint_text("Car name"),
    );
    if r.changed() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(id));
        if text != name {
            e.edit_car(|c| record::set_name(&mut c.record, text.trim()));
        }
    }
    hint(ui, "At most 12 characters, shown in the game's car lists.");
}

/// X, Y, Z and radius of one wheel; Mirror X keeps its pair matched.
fn wheel_fields(ui: &mut egui::Ui, e: &mut CarEditor, i: usize) {
    let Some(car) = e.current() else { return };
    let w = record::wheel(&car.record, i);
    let mirror = e.mirror;
    for axis in 0..3 {
        number(ui, e, w.position[axis], 0.005, move |c, v| {
            let mut w = record::wheel(&c.record, i);
            w.position[axis] = snap(v);
            record::set_wheel(&mut c.record, i, w);
            if mirror {
                let j = record::wheel_pair(i);
                let mut p = record::wheel(&c.record, j);
                p.position[axis] = if axis == 0 {
                    -w.position[0]
                } else {
                    w.position[axis]
                };
                record::set_wheel(&mut c.record, j, p);
            }
            Ok(())
        });
    }
    number(ui, e, w.radius, 0.005, move |c, v| {
        let mut w = record::wheel(&c.record, i);
        w.radius = snap(v.max(0.));
        record::set_wheel(&mut c.record, i, w);
        if mirror {
            let j = record::wheel_pair(i);
            let mut p = record::wheel(&c.record, j);
            p.radius = w.radius;
            record::set_wheel(&mut c.record, j, p);
        }
        Ok(())
    });
}

fn wheels(ui: &mut egui::Ui, e: &mut CarEditor) {
    egui::Grid::new("car_wheels")
        .num_columns(5)
        .spacing(Vec2::new(4., 3.))
        .show(ui, |ui| {
            ui.label("");
            for h in ["X", "Y", "Z", "Radius"] {
                ui.weak(h);
            }
            ui.end_row();
            for i in 0..4 {
                let selected = e.sel.extras.contains(&Extra::Wheel(i));
                if ui
                    .selectable_label(selected, record::WHEELS[i])
                    .on_hover_text("Select it in the views")
                    .clicked()
                {
                    e.sel.clear();
                    e.sel.extras.insert(Extra::Wheel(i));
                    if e.layer == Layer::Shadow {
                        e.set_layer(Layer::Body);
                        e.sel.extras.insert(Extra::Wheel(i));
                    }
                }
                wheel_fields(ui, e, i);
                ui.end_row();
            }
        });
    hint(
        ui,
        if e.mirror {
            "Metres. Mirror X keeps left and right wheels matched."
        } else {
            "Metres. Mirror X is off: wheels change one at a time."
        },
    );
    ui.horizontal(|ui| {
        ui.label("Ground height");
        ui.add(
            egui::DragValue::new(&mut e.wheel_base)
                .speed(0.005)
                .max_decimals(3),
        );
        if ui
            .button("Align wheels")
            .on_hover_text("Sit every wheel on this ground line")
            .clicked()
        {
            let base = e.wheel_base;
            e.edit_car(|c| {
                let min = (0..4)
                    .map(|i| record::wheel(&c.record, i).radius)
                    .fold(f32::INFINITY, f32::min);
                let contact = base - min;
                for i in 0..4 {
                    let mut w = record::wheel(&c.record, i);
                    w.position[1] = snap(contact + w.radius);
                    record::set_wheel(&mut c.record, i, w);
                }
                Ok(())
            });
        }
    });
    if ui
        .button("Copy right wheels to left")
        .on_hover_text("Make the left wheels mirror the right ones")
        .clicked()
    {
        e.edit_car(|c| {
            for i in [0, 2] {
                let w = record::wheel(&c.record, i);
                let mut l = w;
                l.position[0] = -w.position[0];
                record::set_wheel(&mut c.record, i + 1, l);
            }
            Ok(())
        });
    }
}

fn head_fields(ui: &mut egui::Ui, e: &mut CarEditor) {
    let Some(car) = e.current() else { return };
    let visible = record::head_visible(&car.record);
    let p = record::head_position(&car.record);
    let mut show = visible;
    ui.horizontal(|ui| {
        if ui
            .checkbox(&mut show, "Visible")
            .on_hover_text("Draw the driver's head, coloured with the second driver colour")
            .changed()
        {
            e.edit_car(|c| {
                record::set_head_visible(&mut c.record, show);
                Ok(())
            });
        }
        for (axis, name) in ["X", "Y", "Z"].iter().enumerate() {
            ui.label(*name);
            number(ui, e, p[axis], 0.005, move |c, v| {
                let mut p = record::head_position(&c.record);
                p[axis] = snap(v);
                record::set_head_position(&mut c.record, p);
                Ok(())
            });
        }
    });
}

fn hitbox(ui: &mut egui::Ui, e: &mut CarEditor) {
    let Some(car) = e.current().cloned() else {
        return;
    };
    let hb = record::hitbox(&car.record);
    ui.horizontal(|ui| {
        for (axis, name) in ["X", "Y", "Z"].iter().enumerate() {
            ui.label(*name);
            number(ui, e, hb[axis], 0.005, move |c, v| {
                let mut hb = record::hitbox(&c.record);
                hb[axis] = v;
                record::set_hitbox(&mut c.record, hb);
                Ok(())
            });
        }
    });
    hint(
        ui,
        "Half sizes in metres. The car rests on the bottom of the box, so Y sets \
         its ride height; the wheels carry no weight. Cars also collide with it.",
    );
    ui.horizontal(|ui| {
        if ui
            .button("Fit to car")
            .on_hover_text(
                "Enclose the SD body and wheels across and along, and set Y so the \
                 tyres touch level ground at rest. Y changes ride height and handling.",
            )
            .clicked()
        {
            e.edit_car(|c| {
                let hb = record::fitted_hitbox(&c.record)?;
                record::set_hitbox(&mut c.record, hb);
                Ok(())
            });
        }
        ui.checkbox(&mut e.show_hitbox, "Show in views");
    });
}

fn hd(ui: &mut egui::Ui, e: &mut CarEditor, car: &Car) {
    match &car.hd {
        None => {
            hint(ui, "No HD model: HD graphics show the SD body.");
            ui.strong("Build it in this editor");
            hint(
                ui,
                "Copies the SD body into an HD body layer with room for more triangles.",
            );
            if ui.button("Create HD from body").clicked() {
                e.create_hd();
            }
            ui.add_space(4.);
            ui.strong("Or model it in Blender or another tool");
            hint(
                ui,
                "1. Export the SD car as a size reference: its body plus spheres for the \
                 wheels and head.\n2. Model the body around it and delete the reference \
                 parts.\n3. Attach the result as a self-contained GLB.",
            );
            ui.horizontal(|ui| {
                if ui.button("Export SD reference GLB…").clicked() {
                    e.export_glb(true);
                }
                if ui.button("Attach GLB…").clicked() {
                    e.import_glb();
                }
            });
        }
        Some(Hd::Authored(a)) => {
            ui.label(format!(
                "Editor-made body · {}/{} triangles",
                a.mesh.triangles.len(),
                model::MAX_HD_TRIANGLES
            ));
            let mut style = a.wheel_style;
            egui::ComboBox::from_label("Wheels")
                .selected_text(wheel_name(Some(style)))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut style, WheelStyle::Sphere, "Sphere");
                    ui.selectable_value(&mut style, WheelStyle::Cylinder, "Cylinder");
                });
            if style != a.wheel_style {
                e.edit_car(|c| {
                    if let Some(Hd::Authored(a)) = &mut c.hd {
                        a.wheel_style = style;
                    }
                    Ok(())
                });
            }
            let mut smooth = a.smooth;
            if ui
                .checkbox(&mut smooth, "Smooth shading")
                .on_hover_text(
                    "Shade across edges like the SD body. Classic and Smooth car shading \
                     use it; Simple stays flat.",
                )
                .changed()
            {
                e.edit_car(|c| {
                    if let Some(Hd::Authored(a)) = &mut c.hd {
                        a.smooth = smooth;
                    }
                    Ok(())
                });
            }
            hd_wheels(ui, e, car);
            ui.horizontal(|ui| {
                if e.layer != Layer::Hd && ui.button("Edit HD body").clicked() {
                    e.view = View::Edit;
                    e.set_layer(Layer::Hd);
                }
                if ui.button("Export GLB…").clicked() {
                    e.export_glb(false);
                }
                if ui
                    .button("Remove")
                    .on_hover_text("Delete the HD body (undo restores it)")
                    .clicked()
                {
                    e.edit_car(|c| {
                        c.hd = None;
                        Ok(())
                    });
                }
            });
        }
        Some(Hd::Imported(m)) => {
            let triangles = m.model.indices.len() / 3;
            ui.label(format!(
                "Imported GLB · {triangles}/{} triangles",
                model::MAX_HD_TRIANGLES
            ));
            hint(
                ui,
                &m.source
                    .clone()
                    .unwrap_or_else(|| "Embedded in this pack".into()),
            );
            if m.binding != car.appearance() {
                ui.colored_label(
                    ERROR,
                    "The SD wheels, head or body changed since this GLB was attached. Undo the change or attach the GLB again.",
                );
            }
            let action = if let Some(reason) = car.hd_read_only_reason() {
                hint(ui, reason);
                "Assign polygon lights"
            } else {
                "Edit HD body"
            };
            if e.layer != Layer::Hd && ui.button(action).clicked() {
                e.view = View::Edit;
                e.set_layer(Layer::Hd);
                e.tab = Tab::Selection;
            }
            let mut wheels = m.overrides.wheel_style;
            let mut head = m.overrides.head_style;
            egui::ComboBox::from_label("Wheels")
                .selected_text(wheel_name(wheels))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut wheels, None, "From GLB");
                    ui.selectable_value(&mut wheels, Some(WheelStyle::Sphere), "Sphere");
                    ui.selectable_value(&mut wheels, Some(WheelStyle::Cylinder), "Cylinder");
                    ui.selectable_value(
                        &mut wheels,
                        Some(WheelStyle::Custom),
                        "Custom (GLB wheels)",
                    );
                });
            egui::ComboBox::from_label("Head")
                .selected_text(match head {
                    None => "From GLB",
                    Some(HeadStyle::Sphere) => "Sphere",
                    Some(HeadStyle::Custom) => "Custom (GLB head)",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut head, None, "From GLB");
                    ui.selectable_value(&mut head, Some(HeadStyle::Sphere), "Sphere");
                    ui.selectable_value(&mut head, Some(HeadStyle::Custom), "Custom (GLB head)");
                });
            if wheels != m.overrides.wheel_style || head != m.overrides.head_style {
                let overrides = model::Overrides {
                    wheel_style: wheels,
                    head_style: head,
                    ..m.overrides.clone()
                };
                e.edit_car(|c| {
                    if let Some(Hd::Imported(m)) = &c.hd {
                        c.hd = Some(Hd::Imported(m.with_overrides(overrides)?));
                    }
                    Ok(())
                });
            }
            hd_wheels(ui, e, car);
            ui.horizontal(|ui| {
                if ui
                    .button("Attach again…")
                    .on_hover_text("Replace with a revised GLB bound to the current SD car")
                    .clicked()
                {
                    e.import_glb();
                }
                if ui.button("Export GLB…").clicked() {
                    e.export_glb(false);
                }
                if ui
                    .button("Remove")
                    .on_hover_text("Delete the HD model (undo restores it)")
                    .clicked()
                {
                    e.edit_car(|c| {
                        c.hd = None;
                        Ok(())
                    });
                }
            });
        }
    }
    if car.hd.is_some()
        && ui
            .button("Export SD reference GLB…")
            .on_hover_text(
                "The SD body plus wheel and head spheres as a GLB, a size reference for \
                 modelling an HD body in another tool",
            )
            .clicked()
    {
        e.export_glb(true);
    }
}

/// HD wheel radii, standard cylinder widths and rim, which draw the wheels
/// when HD shows. Physics, contacts and the SD look keep the record's radii.
/// Mirror X keeps each pair matched.
fn hd_wheels(ui: &mut egui::Ui, e: &mut CarEditor, car: &Car) {
    hd_wheel_radii(ui, e, car);
    hd_wheel_widths(ui, e, car);
    hd_rim(ui, e, car);
}

fn hd_wheel_radii(ui: &mut egui::Ui, e: &mut CarEditor, car: &Car) {
    let radii = car.hd_wheel_radii();
    let mirror = e.mirror;
    ui.add_space(4.);
    ui.strong("HD wheel radius");
    egui::Grid::new("hd_wheels")
        .num_columns(3)
        .spacing(Vec2::new(4., 3.))
        .show(ui, |ui| {
            for i in 0..4 {
                ui.label(record::WHEELS[i]);
                let sd = record::wheel(&car.record, i).radius;
                if sd <= 0. {
                    ui.weak("No SD wheel");
                    ui.end_row();
                    continue;
                }
                let r = number(ui, e, radii[i].unwrap_or(sd), 0.005, move |c, v| {
                    let v = snap(v).clamp(model::SNAP, MAX_WHEEL_RADIUS);
                    let mut each = c.hd_wheel_radii();
                    each[i] = Some(v);
                    let j = record::wheel_pair(i);
                    if mirror && record::wheel(&c.record, j).radius > 0. {
                        each[j] = Some(v);
                    }
                    c.set_hd_wheel_radii(each)
                });
                if radii[i].is_none() {
                    r.on_hover_text("Follows the SD radius until you change it");
                    ui.weak("SD");
                } else if ui
                    .small_button("SD")
                    .on_hover_text(format!("Draw at the SD radius, {sd:.3}"))
                    .clicked()
                {
                    e.edit_car(|c| {
                        let mut each = c.hd_wheel_radii();
                        each[i] = None;
                        if mirror {
                            each[record::wheel_pair(i)] = None;
                        }
                        c.set_hd_wheel_radii(each)
                    });
                }
                ui.end_row();
            }
        });
    hint(
        ui,
        "Metres. Draws standard and custom wheels when HD shows, the hub raised so \
         each tyre keeps its SD ground contact. Handling and contacts keep the SD radii.",
    );
    let from_glb = matches!(&car.hd, Some(Hd::Imported(m)) if m.overrides.wheel_radius.is_some());
    if from_glb
        && ui
            .button("Use GLB radii")
            .on_hover_text("Remove this pack's override of the GLB's rr_wheel_radius")
            .clicked()
    {
        e.edit_car(Car::reset_hd_wheel_radii);
    }
}

/// Standard cylinder widths, centred on each wheel point. A wheel is as wide
/// as its drawn radius until changed.
fn hd_wheel_widths(ui: &mut egui::Ui, e: &mut CarEditor, car: &Car) {
    let widths = car.hd_wheel_widths();
    let radii = car.hd_wheel_radii();
    let mirror = e.mirror;
    ui.add_space(4.);
    ui.strong("HD cylinder width");
    egui::Grid::new("hd_wheel_widths")
        .num_columns(3)
        .spacing(Vec2::new(4., 3.))
        .show(ui, |ui| {
            for i in 0..4 {
                ui.label(record::WHEELS[i]);
                let sd = record::wheel(&car.record, i).radius;
                if sd <= 0. {
                    ui.weak("No SD wheel");
                    ui.end_row();
                    continue;
                }
                let radius = radii[i].unwrap_or(sd);
                let r = number(ui, e, widths[i].unwrap_or(radius), 0.005, move |c, v| {
                    let v = snap(v).clamp(model::SNAP, MAX_WHEEL_RADIUS);
                    let mut each = c.hd_wheel_widths();
                    each[i] = Some(v);
                    let j = record::wheel_pair(i);
                    if mirror && record::wheel(&c.record, j).radius > 0. {
                        each[j] = Some(v);
                    }
                    c.set_hd_wheel_widths(each)
                });
                if widths[i].is_none() {
                    r.on_hover_text("As wide as the drawn radius until you change it");
                    ui.weak("Radius");
                } else if ui
                    .small_button("Radius")
                    .on_hover_text(format!("As wide as the drawn radius, {radius:.3}"))
                    .clicked()
                {
                    e.edit_car(|c| {
                        let mut each = c.hd_wheel_widths();
                        each[i] = None;
                        if mirror {
                            each[record::wheel_pair(i)] = None;
                        }
                        c.set_hd_wheel_widths(each)
                    });
                }
                ui.end_row();
            }
        });
    hint(
        ui,
        "Metres along the axle, centred on the wheel point. Cylinder wheels only, \
         including those the Default wheel style substitutes.",
    );
    let from_glb = matches!(&car.hd, Some(Hd::Imported(m)) if m.overrides.wheel_width.is_some());
    if from_glb
        && ui
            .button("Use GLB widths")
            .on_hover_text("Remove this pack's override of the GLB's rr_wheel_width")
            .clicked()
    {
        e.edit_car(Car::reset_hd_wheel_widths);
    }
}

fn rim_style_name(style: RimStyle) -> &'static str {
    match style {
        RimStyle::None => "None",
        RimStyle::Disc => "Flat disc",
    }
}

/// The rim the game draws on every standard cylinder wheel's outer face.
fn hd_rim(ui: &mut egui::Ui, e: &mut CarEditor, car: &Car) {
    let rim = car.hd_wheel_rim();
    ui.add_space(4.);
    ui.strong("HD cylinder rim");
    let current = rim.map_or(RimStyle::None, |r| r.style);
    let mut style = current;
    egui::ComboBox::from_label("Rim")
        .selected_text(rim_style_name(style))
        .show_ui(ui, |ui| {
            for s in [RimStyle::None, RimStyle::Disc] {
                ui.selectable_value(&mut style, s, rim_style_name(s));
            }
        });
    if style != current {
        e.edit_car(|c| {
            let rim = c.hd_wheel_rim().unwrap_or_default();
            c.set_hd_wheel_rim(Some(WheelRim { style, ..rim }))
        });
    }
    let hundredths = |v: f32| (v * 100.).round() / 100.;
    if let Some(rim) = rim {
        ui.horizontal(|ui| {
            ui.label("Size");
            number(ui, e, rim.size, 0.005, move |c, v| {
                // Never shrink the disc onto its hole.
                let least = rim.hole.map_or(0.01, |h| h + 0.01);
                let size = hundredths(v).clamp(least, 1.);
                c.set_hd_wheel_rim(Some(WheelRim { size, ..rim }))
            })
            .on_hover_text("Fraction of the drawn wheel radius; 1 colours the whole outer face");
        });
        ui.horizontal(|ui| {
            let mut holed = rim.hole.is_some();
            let toggle = ui
                .add_enabled(rim.size >= 0.02, egui::Checkbox::new(&mut holed, "Hole"))
                .on_hover_text("A round hole in the middle of the disc, showing the tyre");
            if toggle.changed() {
                let hole = holed.then(|| hundredths(rim.size * 0.4).clamp(0.01, rim.size - 0.01));
                e.edit_car(|c| c.set_hd_wheel_rim(Some(WheelRim { hole, ..rim })));
            }
            if let Some(hole) = rim.hole {
                number(ui, e, hole, 0.005, move |c, v| {
                    let hole = hundredths(v).clamp(0.01, rim.size - 0.01);
                    c.set_hd_wheel_rim(Some(WheelRim {
                        hole: Some(hole),
                        ..rim
                    }))
                })
                .on_hover_text("Fraction of the drawn wheel radius, below the rim size");
            }
        });
        let palette = e.display_palette();
        let mut chosen = None;
        ui.horizontal(|ui| {
            ui.label("Colour");
            let swatch = egui::Button::new("")
                .fill(color32(palette[usize::from(rim.color)]))
                .min_size(Vec2::new(44., 20.));
            let (response, _) =
                egui::containers::menu::MenuButton::from_button(swatch).ui(ui, |ui| {
                    ui.set_width(224.);
                    ui.label("Rim colour");
                    if let Some(c) =
                        tools::palette_grid(ui, "car_rim_palette", &palette, Some(rim.color))
                    {
                        chosen = Some(c);
                        ui.close();
                    }
                });
            response.on_hover_text("Palette paint, as HD faces take it");
            ui.label(tools::paint_name(rim.color));
        });
        if let Some(color) = chosen
            && color != rim.color
        {
            e.edit_car(|c| c.set_hd_wheel_rim(Some(WheelRim { color, ..rim })));
        }
    }
    hint(
        ui,
        "Drawn by the game on the outer face of cylinder wheels; entry 4 follows \
         the driver's secondary colour. Adds no body triangles.",
    );
    let from_glb = matches!(&car.hd, Some(Hd::Imported(m)) if m.overrides.wheel_rim.is_some());
    if from_glb
        && ui
            .button("Use GLB rim")
            .on_hover_text("Remove this pack's override of the GLB's rr_wheel_rim")
            .clicked()
    {
        e.edit_car(Car::reset_hd_wheel_rim);
    }
}

fn wheel_name(style: Option<WheelStyle>) -> &'static str {
    match style {
        None => "From GLB",
        Some(WheelStyle::Sphere) => "Sphere",
        Some(WheelStyle::Cylinder) => "Cylinder",
        Some(WheelStyle::Custom) => "Custom (GLB wheels)",
    }
}

// Handling tab.

fn handling(ui: &mut egui::Ui, e: &mut CarEditor) {
    let Some(car) = e.current().cloned() else {
        return;
    };
    hint(
        ui,
        "Raw record values. They change how the car drives; compare versions in the handling \
         lab below.",
    );
    tools::section(ui, "Performance");
    egui::Grid::new("car_performance")
        .num_columns(2)
        .striped(true)
        .show(ui, |ui| {
            for i in 0..8 {
                let field = record::Field::Performance(i);
                ui.label(field.label());
                number(
                    ui,
                    e,
                    record::field(&car.record, field),
                    0.01,
                    move |c, v| {
                        record::set_field(&mut c.record, field, v);
                        Ok(())
                    },
                );
                ui.end_row();
            }
        });
    tools::section(ui, "Surfaces");
    egui::Grid::new("car_surfaces")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            ui.weak("Surface");
            ui.weak("Grip");
            ui.weak("Slowdown");
            ui.end_row();
            for i in 0..14 {
                ui.label(record::SURFACES[i]);
                for field in [record::Field::Grip(i), record::Field::Slowdown(i)] {
                    number(
                        ui,
                        e,
                        record::field(&car.record, field),
                        0.005,
                        move |c, v| {
                            record::set_field(&mut c.record, field, v);
                            Ok(())
                        },
                    );
                }
                ui.end_row();
            }
        });
}
