use super::views::{Frame, Ortho, Plane, canvas};
use super::*;
use bevy_egui::egui::{Pos2, Rect};
use reverserally_editor_core::car_editor::{Corner, Triangle, record};

const STOCK: &[u8] = include_bytes!("../../../assets/cars/RR/Aeon Cars.car");
const SIZE: Vec2 = Vec2::new(400., 400.);
/// 90 px per metre, centred: tests place the pointer with this projection.
const FIXED: Ortho = Ortho {
    zoom: 90.,
    pan: Vec2::ZERO,
};

fn editor() -> CarEditor {
    let mut e = CarEditor::new(None, None);
    e.install(
        History::new(pack::read(STOCK).unwrap()),
        None,
        STOCK.to_vec(),
    );
    e.ortho = [Some(FIXED); 3];
    e
}

fn button(pos: Pos2, button: egui::PointerButton, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Default::default(),
    }
}

/// Move, press and release without moving: one click.
fn click(e: &mut CarEditor, ctx: &egui::Context, plane: Plane, at: Pos2) {
    frame(e, ctx, plane, vec![egui::Event::PointerMoved(at)]);
    frame(e, ctx, plane, vec![press(at, true, false)]);
    frame(e, ctx, plane, vec![press(at, false, false)]);
}

/// Replace the current car's SD body.
fn set_body(e: &mut CarEditor, vertices: Vec<[f32; 3]>, triangles: &[[u32; 3]]) {
    let mesh = Mesh {
        vertices,
        triangles: triangles
            .iter()
            .map(|&v| Triangle {
                v,
                color: 1.into(),
                light: Default::default(),
            })
            .collect(),
    };
    e.edit_car(|c| c.set_mesh(Layer::Body, &mesh));
}

fn press(pos: Pos2, pressed: bool, shift: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers {
            shift,
            ..Default::default()
        },
    }
}

fn frame(e: &mut CarEditor, ctx: &egui::Context, plane: Plane, events: Vec<egui::Event>) -> Rect {
    let mut rect = Rect::NOTHING;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(800.))),
            events,
            ..Default::default()
        },
        |ui| rect = canvas(ui, e, plane, SIZE),
    );
    output.textures_delta.clear();
    rect
}

fn screen(rect: Rect, plane: Plane, p: [f32; 3]) -> Pos2 {
    Frame {
        rect,
        plane,
        ortho: FIXED,
    }
    .screen(p)
}

fn drag(e: &mut CarEditor, ctx: &egui::Context, plane: Plane, from: Pos2, to: Pos2, shift: bool) {
    frame(e, ctx, plane, vec![egui::Event::PointerMoved(from)]);
    frame(e, ctx, plane, vec![press(from, true, shift)]);
    for step in 1..=4 {
        let p = from + (to - from) * (step as f32 / 4.);
        frame(e, ctx, plane, vec![egui::Event::PointerMoved(p)]);
    }
    frame(e, ctx, plane, vec![press(to, false, shift)]);
    frame(e, ctx, plane, vec![]);
}

fn body(e: &CarEditor) -> Mesh {
    record::body(&e.current().unwrap().record)
}

#[test]
fn deleting_triangles_compacts_vertices_and_keeps_selection_valid() {
    let mut e = editor();
    let mesh = body(&e);
    e.sel.select_triangle(0, &mesh, false);
    views::delete_selected(&mut e);
    let after = body(&e);
    assert_eq!(after.triangles.len(), mesh.triangles.len() - 1);
    assert!(after.used_vertices().iter().all(|u| *u));
    assert!(
        e.sel
            .vertices
            .iter()
            .all(|&v| (v as usize) < after.vertices.len())
    );
    assert_eq!(e.sel.active, None);
    e.undo(false);
    assert_eq!(body(&e), mesh);
}

#[test]
fn shadow_layer_edits_keep_heights_and_hd_layer_needs_an_hd_body() {
    let mut e = editor();
    e.set_layer(Layer::Shadow);
    let shadow = record::shadow(&e.current().unwrap().record);
    e.sel.vertices = [0].into();
    e.last_plane = Plane::Top;
    views::nudge(&mut e, KeyCode::ArrowRight, false);
    let after = record::shadow(&e.current().unwrap().record);
    assert_eq!(after.vertices[0][1], shadow.vertices[0][1]);
    assert_ne!(after.vertices[0][0], shadow.vertices[0][0]);
    e.set_layer(Layer::Hd);
    assert_eq!(e.layer, Layer::Body, "no HD body: falls back to SD");
    e.edit_car(Car::create_hd);
    e.set_layer(Layer::Hd);
    e.after_change();
    assert_eq!(e.layer, Layer::Hd);
}

#[test]
fn leaving_confirms_car_changes_once_then_hands_over() {
    use crate::editor::Leave;
    for leave in [Leave::Menu, Leave::Quit] {
        let mut e = editor();
        assert!(e.request_leave(leave), "clean pack leaves immediately");
        e.edit_car(|c| {
            record::set_field(&mut c.record, record::Field::Performance(2), 999.);
            Ok(())
        });
        assert!(!e.request_leave(leave));
        assert!(matches!(e.pending, Some(Pending::Leave(l)) if l == leave));
        let action = e.pending.take().unwrap();
        e.perform(action);
        assert_eq!(e.handoff, Some(leave));
        assert!(
            e.request_leave(leave),
            "discarded changes are not asked about again"
        );
        e.edit_car(|c| {
            record::set_field(&mut c.record, record::Field::Performance(2), 998.);
            Ok(())
        });
        assert!(!e.request_leave(leave), "later edits are asked about");
    }
}

#[test]
fn custom_head_import_allows_lights_and_keeps_its_geometry_read_only() {
    use reverserally_editor_core::car_editor::{Imported, Overrides, glb};
    use reverserally_engine::assets::car_hd::Light;
    let mut e = editor();
    let car = e.current().unwrap();
    let authored = reverserally_editor_core::car_editor::Authored {
        ordered_faces: false,
        smooth: false,
        normals: vec![],
        mesh: Mesh {
            vertices: vec![[-1., 0., 0.], [1., 0., 0.], [0., 1., 0.]],
            triangles: vec![reverserally_editor_core::car_editor::Triangle {
                v: [0, 2, 1],
                color: 29.into(),
                light: Light::None,
            }],
        },
        wheel_style: reverserally_engine::assets::car_hd::WheelStyle::Sphere,
        wheel_radius: None,
        wheel_width: None,
        wheel_rim: None,
    };
    let bytes = glb::encode_body(&authored, &e.display_palette()).unwrap();
    let imported = Imported::new(
        bytes.into(),
        Overrides {
            head_style: Some(reverserally_engine::assets::car_hd::HeadStyle::Custom),
            ..Default::default()
        },
        car.appearance(),
        None,
    )
    .unwrap();
    e.edit_car(|car| {
        car.hd = Some(Hd::Imported(imported));
        Ok(())
    });
    e.set_layer(Layer::Hd);
    assert_eq!(e.layer, Layer::Hd);
    let ctx = egui::Context::default();
    let rect = frame(&mut e, &ctx, Plane::Front, vec![]);
    let center = screen(rect, Plane::Front, [0., 0.33, 0.]);
    frame(
        &mut e,
        &ctx,
        Plane::Front,
        vec![
            egui::Event::PointerMoved(center),
            press(center, true, false),
        ],
    );
    frame(
        &mut e,
        &ctx,
        Plane::Front,
        vec![press(center, false, false)],
    );
    assert_eq!(e.sel.triangle_list(), vec![0]);
    let ids = e.sel.triangle_list();
    e.edit_car(|car| car.set_lights(&ids, Light::BrakeLight));
    assert_eq!(e.mesh().unwrap().triangles[0].light, Light::BrakeLight);
    assert_eq!(e.layer, Layer::Hd);
    e.undo(false);
    assert_eq!(e.mesh().unwrap().triangles[0].light, Light::None);
    e.undo(true);
    let before = e.mesh().unwrap();
    drag(
        &mut e,
        &ctx,
        Plane::Front,
        screen(rect, Plane::Front, [-1., 0., 0.]),
        screen(rect, Plane::Front, [-0.5, 0.5, 0.]),
        false,
    );
    assert_eq!(e.mesh().unwrap(), before);
    super::views::delete_selected(&mut e);
    assert_eq!(e.mesh().unwrap(), before);
    assert!(e.current().unwrap().hd_read_only_reason().is_some());
}

#[test]
fn picks_and_drafts_never_use_vertices_an_undo_removed() {
    let mut e = editor();
    set_body(
        &mut e,
        vec![[0., 0., 0.], [0.5, 0., 0.], [0., 0.5, 0.]],
        &[[0, 1, 2]],
    );
    let ctx = egui::Context::default();
    let rect = frame(&mut e, &ctx, Plane::Front, vec![]);
    let before = body(&e);
    e.set_tool(Tool::Draw);
    for p in [[0.3, 1.2, 0.], [0.6, 1.2, 0.], [0.3, 1.5, 0.]] {
        click(&mut e, &ctx, Plane::Front, screen(rect, Plane::Front, p));
    }
    let added = body(&e).vertices.len() as u32 - 1;
    // Mirror the newest vertex, then undo it away before picking a target.
    e.set_tool(Tool::Select);
    e.sel.clear();
    e.sel.vertices = [added].into();
    shortcut(&mut e, KeyCode::KeyL, false, false);
    assert_eq!(e.tool, Tool::Mirror { from: added });
    shortcut(&mut e, KeyCode::KeyZ, true, false);
    assert_eq!(e.tool, Tool::Select);
    let target = screen(rect, Plane::Front, before.vertices[0]);
    click(&mut e, &ctx, Plane::Front, target);
    assert_eq!(body(&e), before);
    // A draft corner on a vertex that undo removes is dropped too.
    e.undo(true);
    e.set_tool(Tool::Draw);
    let corner = screen(rect, Plane::Front, body(&e).vertices[added as usize]);
    click(&mut e, &ctx, Plane::Front, corner);
    assert_eq!(e.draft, vec![Corner::Vertex(added)]);
    e.undo(false);
    assert!(e.draft.is_empty());
}

/// A deterministic random session over every view, tool and shortcut. It
/// checks that nothing panics and that selections and drafts stay valid.
#[test]
fn random_editing_sessions_never_panic_and_keep_indices_valid() {
    let ctx = egui::Context::default();
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n.max(1)
    };
    let mut e = editor();
    let mut preview = preview::CarPreview::default();
    let planes = [Plane::Front, Plane::Side, Plane::Top];
    // Undo, deletion and the index-holding picks come up most often.
    let keys = [
        KeyCode::Escape,
        KeyCode::Delete,
        KeyCode::Delete,
        KeyCode::Backspace,
        KeyCode::KeyF,
        KeyCode::KeyP,
        KeyCode::KeyN,
        KeyCode::KeyN,
        KeyCode::KeyC,
        KeyCode::KeyC,
        KeyCode::KeyL,
        KeyCode::KeyL,
        KeyCode::KeyL,
        KeyCode::KeyD,
        KeyCode::KeyA,
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::KeyM,
        KeyCode::KeyV,
        KeyCode::KeyT,
        KeyCode::KeyE,
        KeyCode::KeyB,
        KeyCode::ArrowUp,
        KeyCode::ArrowLeft,
        KeyCode::KeyZ,
        KeyCode::KeyZ,
        KeyCode::KeyZ,
        KeyCode::KeyY,
    ];
    let tools = [Tool::Select, Tool::Draw, Tool::Split, Tool::Paint];
    for step in 0..5000 {
        let plane = planes[next(3) as usize];
        let rect = frame(&mut e, &ctx, plane, vec![]);
        let ortho = e.ortho[plane.index()].unwrap();
        let choice = next(12);
        // Half the pointer positions land exactly on vertices.
        let mut point = |e: &CarEditor| {
            let mesh = e.mesh().unwrap_or_default();
            if next(2) == 0 && !mesh.vertices.is_empty() {
                let v = mesh.vertices[next(mesh.vertices.len() as u64) as usize];
                Frame { rect, plane, ortho }.screen(v)
            } else {
                rect.min + Vec2::new(next(400) as f32, next(400) as f32)
            }
        };
        match choice {
            0..=3 => {
                let at = point(&e);
                click(&mut e, &ctx, plane, at);
            }
            4 | 5 => {
                let (from, to) = (point(&e), point(&e));
                let shift = (from.x as u32).is_multiple_of(4);
                drag(&mut e, &ctx, plane, from, to, shift);
            }
            6 => {
                let at = point(&e);
                frame(&mut e, &ctx, plane, vec![egui::Event::PointerMoved(at)]);
                for pressed in [true, false] {
                    let event = button(at, egui::PointerButton::Secondary, pressed);
                    frame(&mut e, &ctx, plane, vec![event]);
                }
            }
            7..=9 => {
                let key = keys[next(keys.len() as u64) as usize];
                let command = matches!(key, KeyCode::KeyZ | KeyCode::KeyY);
                shortcut(&mut e, key, command, next(3) == 0);
            }
            10 => match next(6) {
                0 => e.set_tool(tools[next(4) as usize]),
                1 => e.mirror = !e.mirror,
                2 => {
                    let ids: Vec<u64> = e.document().unwrap().cars.iter().map(|c| c.id).collect();
                    e.select_car(ids[next(ids.len() as u64) as usize]);
                }
                3 => e.edit_car(Car::create_hd),
                4 => {
                    if let Some(id) = e.edit(|d, _, _, _| {
                        let car = Car::new(record::blank("Blank")?);
                        let id = car.id;
                        d.insert_cars(0, vec![car])?;
                        Ok(id)
                    }) {
                        e.select_car(id);
                    }
                }
                _ => e.color = next(256) as u8,
            },
            _ => {
                // Panels and the 3D view with odd selections and states.
                e.tab = [Tab::Selection, Tab::Car, Tab::Handling][next(3) as usize];
                let at = Pos2::new(next(400) as f32, next(400) as f32);
                for events in [
                    vec![egui::Event::PointerMoved(at)],
                    vec![press(at, true, false)],
                    vec![press(at, false, false)],
                ] {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                Pos2::ZERO,
                                Vec2::new(1200., 800.),
                            )),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            ui.horizontal(|ui| {
                                preview::canvas(ui, &mut e, &mut preview, SIZE);
                                ui.vertical(|ui| {
                                    ui.set_width(260.);
                                    tools::show(ui, &mut e);
                                });
                                ui.vertical(|ui| {
                                    ui.set_width(330.);
                                    inspector::show(ui, &mut e, None);
                                });
                            });
                        },
                    );
                    output.textures_delta.clear();
                }
            }
        }
        let mesh = e.mesh().unwrap_or_default();
        let (nv, nt) = (mesh.vertices.len(), mesh.triangles.len());
        assert!(
            e.sel.vertices.iter().all(|&v| (v as usize) < nv),
            "step {step}"
        );
        assert!(e.sel.triangle_list().iter().all(|&t| t < nt), "step {step}");
        assert!(
            mesh.triangles
                .iter()
                .flat_map(|t| t.v)
                .all(|v| (v as usize) < nv),
            "step {step}"
        );
        assert!(
            e.draft
                .iter()
                .all(|c| !matches!(c, Corner::Vertex(v) if *v as usize >= nv)),
            "step {step}"
        );
        if let Tool::Mirror { from } = e.tool {
            assert!((from as usize) < nv, "step {step}");
        }
        if let Tool::Retarget { triangle, .. } = e.tool {
            assert!(triangle < nt, "step {step}");
        }
        // Whatever the session made encodes and reads back unless the
        // problems list blocks saving.
        if step % 250 == 249 {
            e.refresh_problems();
            let blocked = e.blocking_problems();
            e.error = None;
            e.problems_open = false;
            match pack::write(e.document().unwrap(), &e.palette_colors()) {
                Ok(bytes) => {
                    pack::read(&bytes).unwrap();
                }
                Err(error) => assert!(blocked, "step {step}: {error:#}"),
            }
        }
    }
}
