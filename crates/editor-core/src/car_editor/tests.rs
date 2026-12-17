use super::problems::{Severity, Target};
use super::*;
use crate::assets::{car as game_car, car_hd};

const STOCK: &[u8] = include_bytes!("../../../../assets/cars/RR/Aeon Cars.car");
const GLB: &[u8] = include_bytes!("../../../../fixtures/hd-car-synthetic.glb");

fn palette() -> Vec<[u8; 3]> {
    (0..256).map(|i| [i as u8, (255 - i) as u8, 7]).collect()
}

fn stock() -> Document {
    pack::read(STOCK).unwrap()
}

fn imported(car: &Car) -> Hd {
    Hd::Imported(
        Imported::new(
            Arc::from(GLB),
            Overrides::default(),
            car.appearance(),
            Some("synthetic.glb".into()),
        )
        .unwrap(),
    )
}

#[test]
fn polygon_lights_round_trip_with_undo_and_geometry_edits() {
    let mut doc = stock();
    doc.cars[0].create_hd().unwrap();
    let mut history = History::new(doc);
    history
        .edit(|d| d.cars[0].set_lights(&[0, 2], car_hd::Light::Headlight))
        .unwrap();
    history
        .edit(|d| d.cars[0].set_lights(&[1], car_hd::Light::BrakeLight))
        .unwrap();
    history.undo();
    assert_eq!(
        history.document.cars[0].mesh(Layer::Hd).unwrap().triangles[1].light,
        car_hd::Light::None
    );
    history.redo();
    let car = &mut history.document.cars[0];
    let mut mesh = car.mesh(Layer::Hd).unwrap();
    let copy = mesh.duplicate_triangle(Layer::Hd, 0).unwrap();
    assert_eq!(mesh.triangles[copy].light, car_hd::Light::Headlight);
    mesh.flip(&[1]);
    mesh.delete_triangles(&[2]);
    mesh.autosort_by_height();
    car.set_mesh(Layer::Hd, &mesh).unwrap();
    let saved = pack::write(&history.document, &palette()).unwrap();
    let reopened = pack::read(&saved).unwrap();
    assert_eq!(reopened.cars[0].mesh(Layer::Hd).unwrap(), mesh);
    let expected = reopened.cars[0].hd_model().unwrap();
    let loaded = game_car::decode_pack(&saved).unwrap();
    let loaded = loaded[0].hd.as_ref().unwrap();
    assert_eq!(loaded.lights, expected.lights);
    assert_eq!(loaded.paints, expected.paints);
    assert_eq!(loaded.indices, expected.indices);
    assert_eq!(loaded.vertices, expected.vertices);
    assert!(
        expected
            .lights
            .values()
            .any(|&l| l == car_hd::Light::Headlight)
    );
    assert!(
        expected
            .lights
            .values()
            .any(|&l| l == car_hd::Light::BrakeLight)
    );
}

#[test]
fn imported_light_assignments_keep_source_bytes_and_reject_missing_triangles() {
    let mut doc = stock();
    doc.cars[0].hd = Some(imported(&doc.cars[0]));
    let raw = doc.cars[0].record.clone();
    doc.cars[0]
        .set_lights(&[0, 4], car_hd::Light::Headlight)
        .unwrap();
    doc.cars[0]
        .set_lights(&[99], car_hd::Light::BrakeLight)
        .unwrap();
    assert!(
        doc.cars[0]
            .set_lights(&[100], car_hd::Light::Headlight)
            .is_err()
    );
    let saved = pack::write(&doc, &palette()).unwrap();
    let mut reopened = pack::read(&saved).unwrap();
    let Some(Hd::Imported(i)) = &reopened.cars[0].hd else {
        panic!("import lost");
    };
    assert_eq!(&*i.bytes, GLB);
    assert_eq!(i.model.lights.len(), 3);
    assert_eq!(reopened.cars[0].record, raw);
    reopened.cars[0]
        .set_lights(&[0], car_hd::Light::None)
        .unwrap();
    assert!(!reopened.cars[0].hd_model().unwrap().lights.contains_key(&0));
    let saved = pack::write(&reopened, &palette()).unwrap();
    let lights = game_car::decode_pack(&saved).unwrap()[0]
        .hd
        .as_ref()
        .unwrap()
        .lights
        .clone();
    assert!(!lights.contains_key(&0));
    let mut mesh = reopened.cars[0].mesh(Layer::Hd).unwrap();
    mesh.flip(&[4]);
    reopened.cars[0].set_mesh(Layer::Hd, &mesh).unwrap();
    assert_eq!(reopened.cars[0].hd_model().unwrap().lights, lights);
}

#[test]
fn stock_pack_round_trips_byte_for_byte_and_edits_patch_only_their_bytes() {
    let mut doc = stock();
    assert_eq!(doc.cars.len(), 11);
    assert_eq!(pack::write(&doc, &palette()).unwrap(), STOCK);
    // Rewriting unchanged meshes and names must not normalize anything.
    for car in &mut doc.cars {
        let body = record::body(&car.record);
        let shadow = record::shadow(&car.record);
        let name = car.name();
        record::set_body(&mut car.record, &body).unwrap();
        record::set_shadow(&mut car.record, &shadow).unwrap();
        record::set_name(&mut car.record, &name).unwrap();
    }
    assert_eq!(pack::write(&doc, &palette()).unwrap(), STOCK);

    let before = doc.cars[1].record.clone();
    record::set_field(&mut doc.cars[1].record, record::Field::Grip(5), 1.375);
    let changed: Vec<usize> = (0..1344)
        .filter(|&i| before.raw[i] != doc.cars[1].record.raw[i])
        .collect();
    assert!(!changed.is_empty());
    assert!(
        changed.iter().all(|&i| (0x40..0x44).contains(&i)),
        "{changed:?}"
    );
}

#[test]
fn body_edits_recompute_normals_and_shadow_edits_keep_heights() {
    let mut car = stock().cars[1].clone();
    let original = car.record.clone();
    let mut body = record::body(&car.record);
    body.vertices[0][1] += 0.1;
    record::set_body(&mut car.record, &body).unwrap();
    assert_eq!(record::body(&car.record), body);
    let normals = record::vertex_normals(&body);
    for (i, n) in normals.iter().enumerate() {
        assert_eq!(car.record.vec(0x2e8 + 12 * i), *n);
        let len = n.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!(len == 0. || (len - 1.).abs() < 1e-5);
    }
    assert_ne!(original.raw, car.record.raw);

    let mut shadow = record::shadow(&car.record);
    shadow.vertices[0][1] = 0.125;
    let heights: Vec<f32> = shadow.vertices.iter().map(|v| v[1]).collect();
    shadow.vertices[0][0] += 0.05;
    record::set_shadow(&mut car.record, &shadow).unwrap();
    let after: Vec<f32> = record::shadow(&car.record)
        .vertices
        .iter()
        .map(|v| v[1])
        .collect();
    assert_eq!(after, heights);
}

#[test]
fn authored_hd_saves_reopens_editable_and_loads_in_game_with_deduplication() {
    let mut doc = stock();
    doc.cars[1].create_hd().unwrap();
    let Some(Hd::Authored(a)) = &mut doc.cars[1].hd else {
        panic!()
    };
    // Grow beyond the SD limit to prove HD is independent.
    let mut mesh = a.mesh.clone();
    while mesh.triangles.len() < 100 {
        let i = mesh.triangles.len() - 1;
        mesh.triangles.push(mesh.triangles[i % 10]);
    }
    a.mesh = mesh;
    a.wheel_style = car_hd::WheelStyle::Cylinder;
    let copy = doc.cars[1].duplicate();
    doc.insert_cars(2, vec![copy]).unwrap();
    let saved = pack::write(&doc, &palette()).unwrap();

    let reopened = pack::read(&saved).unwrap();
    assert_eq!(
        reopened.cars.iter().map(|c| &c.record).collect::<Vec<_>>(),
        doc.cars.iter().map(|c| &c.record).collect::<Vec<_>>()
    );
    assert_eq!(reopened.cars[1].hd, doc.cars[1].hd);
    assert!(matches!(reopened.cars[2].hd, Some(Hd::Authored(_))));
    let game = game_car::decode_pack(&saved).unwrap();
    let model = game[1].hd.as_ref().unwrap();
    assert_eq!(model.indices.len() / 3, 100);
    assert_eq!(model.wheel_style, car_hd::WheelStyle::Cylinder);
    let expected = doc.cars[1].hd_model().unwrap();
    assert_eq!(model.indices, expected.indices);
    assert_eq!(model.vertices, expected.vertices);
    // Two identical attachments share one payload.
    let (manifest, payload, rest) = car_hd::envelope(&saved[STOCK.len() + 1344..]).unwrap();
    assert_eq!(manifest.models.len(), 2);
    assert_eq!(
        manifest.models[0].payload_offset,
        manifest.models[1].payload_offset
    );
    assert_eq!(payload.len(), manifest.models[0].payload_length);
    assert!(rest.is_empty());
    // Reopened with unchanged content, the pack is byte-identical.
    assert_eq!(pack::write(&reopened, &palette()).unwrap(), saved);
}

#[test]
fn imported_glbs_keep_bytes_and_overrides_but_refuse_stale_bindings() {
    let mut doc = stock();
    doc.cars[0].hd = Some(imported(&doc.cars[0]));
    let saved = pack::write(&doc, &palette()).unwrap();
    let reopened = pack::read(&saved).unwrap();
    let Some(Hd::Imported(m)) = &reopened.cars[0].hd else {
        panic!("expected imported")
    };
    assert_eq!(&*m.bytes, GLB);

    // Style overrides persist in the manifest.
    let mut doc = reopened.clone();
    let Some(Hd::Imported(m)) = &doc.cars[0].hd else {
        panic!()
    };
    let overrides = Overrides {
        wheel_style: Some(car_hd::WheelStyle::Cylinder),
        ..m.overrides.clone()
    };
    doc.cars[0].hd = Some(Hd::Imported(m.with_overrides(overrides.clone()).unwrap()));
    let saved = pack::write(&doc, &palette()).unwrap();
    let Some(Hd::Imported(m)) = &pack::read(&saved).unwrap().cars[0].hd else {
        panic!()
    };
    assert_eq!(m.overrides, overrides);
    assert_eq!(
        game_car::decode_pack(&saved).unwrap()[0]
            .hd
            .as_ref()
            .unwrap()
            .wheel_style,
        car_hd::WheelStyle::Cylinder
    );

    // Handling edits keep the binding; appearance edits break it.
    record::set_field(&mut doc.cars[0].record, record::Field::Performance(2), 600.);
    pack::write(&doc, &palette()).unwrap();
    let mut body = record::body(&doc.cars[0].record);
    body.vertices[0][0] += 0.01;
    record::set_body(&mut doc.cars[0].record, &body).unwrap();
    let error = pack::write(&doc, &palette()).unwrap_err().to_string();
    assert!(error.contains("SD appearance changed"), "{error}");
    let problems = problems::check(&doc, 0);
    assert!(
        problems
            .iter()
            .any(|p| p.target == Target::Hd && p.severity == Severity::Error)
    );
}

#[test]
fn corrupt_or_stale_extensions_reject_the_pack_instead_of_dropping_models() {
    let mut doc = stock();
    doc.cars[0].hd = Some(imported(&doc.cars[0]));
    let saved = pack::write(&doc, &palette()).unwrap();
    let mut corrupt = saved.clone();
    let last = corrupt.len() - 1;
    corrupt[last] ^= 1;
    assert!(
        pack::read(&corrupt)
            .unwrap_err()
            .to_string()
            .contains("checksum")
    );
    let mut stale = saved.clone();
    stale[8 + 0x180] ^= 1;
    assert!(format!("{:#}", pack::read(&stale).unwrap_err()).contains("no longer matches"),);
    // The game shows SD for the stale car rather than failing.
    assert!(game_car::decode_pack(&stale).unwrap()[0].hd.is_none());
}

#[test]
fn unknown_trailers_stay_with_their_car() {
    let mut bytes = STOCK.to_vec();
    bytes.extend_from_slice(b"opaque tail");
    let mut doc = pack::read(&bytes).unwrap();
    assert_eq!(pack::write(&doc, &palette()).unwrap(), bytes);
    // Reordering keeps the trailer at the end of the file.
    let first = doc.cars[0].id;
    doc.move_cars(&[first], None);
    assert!(
        pack::write(&doc, &palette())
            .unwrap()
            .ends_with(b"opaque tail")
    );
    doc.delete_cars(&[first]).unwrap();
    assert!(
        !pack::write(&doc, &palette())
            .unwrap()
            .ends_with(b"opaque tail")
    );
}

/// A reference without its wheel and head spheres. Those are a guide for
/// other tools and alone hold more triangles than an HD model admits, so a
/// modeller removes them before attaching.
fn reference_body(bytes: &[u8]) -> Vec<u8> {
    let (mut doc, json) = glb_document(bytes);
    let guides: Vec<_> = reference_parts(&doc)
        .into_iter()
        .filter(|(_, part, _)| part != "body")
        .map(|(node, ..)| serde_json::json!(node))
        .collect();
    for node in doc["nodes"].as_array_mut().unwrap() {
        if let Some(children) = node.get_mut("children").and_then(|c| c.as_array_mut()) {
            children.retain(|child| !guides.contains(child));
        }
    }
    glb::container(&doc, &bytes[28 + json..])
}

/// Each reference node's index, part and triangle count.
fn reference_parts(doc: &serde_json::Value) -> Vec<(usize, String, usize)> {
    doc["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .filter_map(|(i, node)| {
            let part = node["extras"]["rr_part"].as_str()?.to_owned();
            let triangles = node["mesh"].as_u64().map_or(0, |mesh| {
                doc["meshes"][mesh as usize]["primitives"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| {
                        let positions = p["attributes"]["POSITION"].as_u64().unwrap() as usize;
                        doc["accessors"][positions]["count"].as_u64().unwrap() as usize / 3
                    })
                    .sum()
            });
            Some((i, part, triangles))
        })
        .collect()
}

#[test]
fn sd_reference_exports_hold_every_stock_car_and_their_bodies_decode() {
    for (i, car) in stock().cars.iter().enumerate() {
        let bytes = glb::reference(&car.record, i, &palette()).unwrap();
        let parts = reference_parts(&glb_document(&bytes).0);
        let drawn = |part: &str| parts.iter().any(|(_, p, n)| p == part && *n > 0);
        assert_eq!(drawn("head"), record::head_visible(&car.record));
        let wheels = (0..4).any(|w| record::wheel(&car.record, w).radius > 0.);
        assert_eq!(drawn("wheels"), wheels);
        // Every wheel has a node, a zero-radius one without a mesh.
        assert_eq!(parts.iter().filter(|(_, p, _)| p == "wheels").count(), 4);
        // The wheel and head guides count as custom parts, beyond the limit.
        let whole = car_hd::decode_glb(&bytes, &Overrides::default().entry());
        let total: usize = parts.iter().map(|(.., n)| n).sum();
        assert_eq!(
            whole.is_ok(),
            total <= car_hd::MAX_TRIANGLES,
            "{}",
            car.name()
        );
        let model =
            car_hd::decode_glb(&reference_body(&bytes), &Overrides::default().entry()).unwrap();
        assert!(model.parts.iter().all(|p| *p == car_hd::Part::Body));
        let expected = record::body(&car.record).triangles.len();
        assert_eq!(model.parts.len(), expected, "{}", car.name());
        // A reference is not mistaken for an editable authored body.
        assert!(glb::editable(&bytes).is_none());
    }
}

#[test]
fn exports_for_gltf_tools_mirror_x_and_attach_back_in_record_space() {
    let mut car = stock().cars[1].clone();
    car.create_hd().unwrap();
    let Some(Hd::Authored(a)) = &car.hd else {
        panic!()
    };
    let entry = Overrides::default().entry();
    // The pack copy stays in record space and reads back unchanged.
    let saved = car_hd::decode_glb(&glb::encode_body(a, &palette()).unwrap(), &entry).unwrap();
    let exported = glb::export_body(a, &palette()).unwrap();
    assert!(glb::editable(&exported).is_none());
    let attached = glb::import(&exported, &Overrides::default()).unwrap();
    assert_eq!(attached.vertices, saved.vertices);
    assert_eq!(attached.indices, saved.indices);
    // Other tools see glTF axes: the root node mirrors X.
    let (doc, _) = glb_document(&exported);
    let root = doc["scenes"][0]["nodes"][0].as_u64().unwrap() as usize;
    assert_eq!(doc["nodes"][root]["matrix"][0], -1.0);
    assert_eq!(doc["nodes"][root]["extras"]["rr_wheel_style"], "sphere");
    // A model built around the SD reference attaches where the reference was.
    let reference = glb::reference(&car.record, 1, &palette()).unwrap();
    let model = car_hd::decode_glb(&reference_body(&reference), &entry).unwrap();
    let body: Vec<_> = record::body(&car.record).vertices;
    assert!(
        body.iter().all(|v| model.vertices.iter().any(|m| m == v)),
        "reference body returns in record space"
    );
}

#[test]
fn hd_bodies_from_sd_shade_like_it_and_older_flat_bodies_stay_flat() {
    let doc = stock();
    let mut car = doc.cars[0].clone();
    car.create_hd().unwrap();
    let Some(Hd::Authored(a)) = &car.hd else {
        panic!()
    };
    // Each corner takes its SD vertex's stored normal, so faces shade
    // across their edges as the SD body does.
    assert!(a.smooth);
    let body = record::body(&car.record);
    let corner_normals = |a: &Authored, expected: &[[f32; 3]]| {
        let model = glb::authored_model(a).unwrap();
        let mut matching = 0;
        for face in model.indices.as_chunks::<3>().0 {
            for &i in face {
                let v = a
                    .mesh
                    .vertices
                    .iter()
                    .position(|p| *p == model.vertices[i as usize])
                    .unwrap();
                let normal = glam::Vec3::from(model.normals[i as usize]);
                assert!(normal.is_normalized());
                if normal.abs_diff_eq(glam::Vec3::from(expected[v]).normalize(), 1e-5) {
                    matching += 1;
                }
            }
        }
        (matching, model.indices.len())
    };
    let stored = record::body_normals(&car.record);
    assert_eq!(stored.len(), body.vertices.len());
    let (matching, corners) = corner_normals(a, &stored);
    assert_eq!(matching, corners);

    // Saved and reopened, the body keeps them.
    let bytes = glb::encode_body(a, &palette()).unwrap();
    assert_eq!(glb::editable(&bytes).as_ref(), Some(a));
    let saved = car_hd::decode_glb(&bytes, &Overrides::default().entry()).unwrap();
    assert_eq!(saved, glb::authored_model(a).unwrap());

    // A colour edit keeps them; new geometry averages them from the faces,
    // as an SD body edit recomputes the record's.
    let mut mesh = car.mesh(Layer::Hd).unwrap();
    mesh.triangles[0].color = 3.into();
    car.set_mesh(Layer::Hd, &mesh).unwrap();
    assert!(matches!(&car.hd, Some(Hd::Authored(b)) if b.normals == stored));
    mesh.vertices[0][1] += 0.01;
    car.set_mesh(Layer::Hd, &mesh).unwrap();
    let Some(Hd::Authored(a)) = &car.hd else {
        panic!()
    };
    assert!(a.smooth && a.normals.is_empty());
    let (matching, corners) = corner_normals(a, &record::vertex_normals(&mesh));
    assert!(matching * 10 >= corners * 9, "{matching} of {corners}");

    // Exported to other tools and attached again, a smooth body stays
    // editable, and its first edit keeps it smooth.
    let exported = glb::export_body(a, &palette()).unwrap();
    let mut attached = car.clone();
    attached.hd = Some(Hd::Imported(
        Imported::new(
            exported.into(),
            Overrides::default(),
            car.appearance(),
            None,
        )
        .unwrap(),
    ));
    assert_eq!(attached.hd_read_only_reason(), None);
    mesh.vertices[0][1] -= 0.01;
    attached.set_mesh(Layer::Hd, &mesh).unwrap();
    assert!(matches!(&attached.hd, Some(Hd::Authored(b)) if b.smooth));

    // Bodies saved before smooth shading keep flat normals and their bytes.
    let flat = Authored {
        smooth: false,
        normals: vec![],
        ..a.clone()
    };
    let bytes = glb::encode_body(&flat, &palette()).unwrap();
    let (json, _) = glb_document(&bytes);
    let metadata = &json["asset"]["extras"]["rr_car_editor"];
    assert!(metadata.get("smooth").is_none() && metadata.get("normals").is_none());
    assert_eq!(glb::editable(&bytes), Some(flat.clone()));
    let model = glb::authored_model(&flat).unwrap();
    for face in model.indices.as_chunks::<3>().0 {
        let [a, b, c] = face.map(|i| model.normals[i as usize]);
        assert!(a == b && b == c);
    }
}

fn glb_document(bytes: &[u8]) -> (serde_json::Value, usize) {
    let json = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    (serde_json::from_slice(&bytes[20..20 + json]).unwrap(), json)
}

#[test]
fn editable_detection_rejects_tampered_geometry() {
    let mut car = stock().cars[1].clone();
    car.create_hd().unwrap();
    let Some(Hd::Authored(a)) = &car.hd else {
        panic!()
    };
    let bytes = glb::encode_body(a, &palette()).unwrap();
    assert_eq!(glb::editable(&bytes).as_ref(), Some(a));
    let mut tampered = bytes.clone();
    let last = tampered.len() - 8;
    tampered[last] ^= 0x40;
    assert!(glb::editable(&tampered).is_none());
}

#[test]
fn mesh_operations_follow_the_classic_editor() {
    let mut mesh = Mesh::default();
    assert_eq!(mesh.add_triangle(Layer::Body, &[], None, 5).unwrap(), 0);
    assert_eq!(mesh.vertices.len(), 3);
    assert_eq!(mesh.triangles[0].color, 5.into());
    mesh.new_vertex_at_corner(Layer::Body, 0, 0).unwrap();
    // The old corner is no longer used and was compacted away.
    assert_eq!(mesh.vertices.len(), 3);
    // Reflection across the opposite edge keeps the edge and flips the corner.
    let mut mesh = Mesh {
        vertices: vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]],
        triangles: vec![Triangle {
            v: [0, 1, 2],
            color: 1.into(),
            light: Default::default(),
        }],
    };
    let v = mesh.new_vertex_at_corner(Layer::Body, 0, 0).unwrap();
    assert_eq!(mesh.vertices[v as usize], [1., 1., 0.]);
    mesh.add_triangle(Layer::Body, &[0, 1, 2], None, 3).unwrap();
    assert_eq!(mesh.triangles[1].v, [0, 2, 1]);
    assert!(mesh.set_corner(1, 0, 2).is_err());
    let map = mesh.delete_triangles(&[0]);
    assert_eq!(map.len(), 3);
    assert_eq!(mesh.triangles.len(), 1);
    // Limits.
    let mut shadow = Mesh::default();
    for _ in 0..10 {
        shadow.add_triangle(Layer::Shadow, &[], Some(0), 9).unwrap();
    }
    assert!(shadow.triangles.iter().all(|t| t.color == 0.into()));
    assert!(shadow.add_triangle(Layer::Shadow, &[], Some(0), 0).is_err());
    // Autosort lowers centroids first and returns the mapping.
    let mut mesh = Mesh {
        vertices: vec![
            [0., 2., 0.],
            [1., 2., 0.],
            [0., 3., 0.],
            [0., 0., 0.],
            [1., 0., 0.],
            [0., 1., 0.],
        ],
        triangles: vec![
            Triangle {
                v: [0, 1, 2],
                color: 1.into(),
                light: Default::default(),
            },
            Triangle {
                v: [3, 4, 5],
                color: 2.into(),
                light: Default::default(),
            },
        ],
    };
    assert_eq!(mesh.autosort_by_height(), vec![1, 0]);
    assert_eq!(mesh.triangles[0].color, 2.into());
    mesh.mirror_onto(0, 1).unwrap();
    assert_eq!(mesh.vertices[0], [-1., 2., 0.]);
    // Stale indices are refused instead of panicking.
    assert!(mesh.mirror_onto(0, 6).is_err());
    assert!(mesh.mirror_onto(6, 0).is_err());
    assert!(mesh.set_corner(2, 0, 1).is_err());
    assert!(mesh.new_vertex_at_corner(Layer::Body, 2, 0).is_err());
}

fn outward(mesh: &Mesh, t: usize) -> [f64; 3] {
    let [a, b, c] = mesh.triangle_points(t).map(|p| p.map(f64::from));
    record::cross(record::sub(b, a), record::sub(c, a)).map(|x| -x)
}

#[test]
fn drawn_triangles_face_their_view_reuse_vertices_and_mirror() {
    let mut mesh = Mesh::default();
    // Clicked clockwise in the front view (toward +Z), so the winding flips.
    let added = mesh
        .draw_triangle(
            Layer::Body,
            [
                Corner::Point([0.1, 0.1, 0.5]),
                Corner::Point([0.4, 0.1, 0.5]),
                Corner::Point([0.1, 0.4, 0.5]),
            ],
            Some([0., 0., 1.]),
            true,
            7,
        )
        .unwrap();
    assert_eq!(added, vec![0, 1]);
    assert_eq!(mesh.triangles[0].v, [0, 2, 1], "wound to face +Z");
    assert_eq!(mesh.vertices.len(), 6);
    assert!(outward(&mesh, 0)[2] > 0.);
    assert!(outward(&mesh, 1)[2] > 0., "the mirror faces the same way");
    // The side view looks at the car's left, from -X.
    let mut side = Mesh::default();
    side.draw_triangle(
        Layer::Body,
        [
            Corner::Point([0.5, 0.1, 0.1]),
            Corner::Point([0.5, 0.1, 0.4]),
            Corner::Point([0.5, 0.4, 0.1]),
        ],
        Some([-1., 0., 0.]),
        false,
        7,
    )
    .unwrap();
    assert!(outward(&side, 0)[0] < 0., "wound to face -X");
    assert!(mesh.triangles.iter().all(|t| t.color == 7.into()));
    assert_eq!(mesh.mirror_of(0), Some(3));
    // Points on existing vertices and on X = 0 are shared; the mirror reuses
    // the vertices made for the first triangle.
    let before = mesh.vertices.len();
    let added = mesh
        .draw_triangle(
            Layer::Body,
            [
                Corner::Vertex(0),
                Corner::Point([0.1004, 0.4, 0.5]),
                Corner::Point([0., 0.25, 0.5]),
            ],
            Some([0., 0., 1.]),
            true,
            7,
        )
        .unwrap();
    assert_eq!(added.len(), 2);
    assert_eq!(mesh.vertices.len(), before + 1);
    // A symmetric triangle across X = 0 is its own mirror.
    let added = mesh
        .draw_triangle(
            Layer::Body,
            [
                Corner::Vertex(0),
                Corner::Vertex(3),
                Corner::Point([0., 0., 0.5]),
            ],
            Some([0., 0., 1.]),
            true,
            7,
        )
        .unwrap();
    assert_eq!(added.len(), 1);
    // Refusals leave the mesh unchanged.
    let snapshot = mesh.clone();
    for corners in [
        [Corner::Vertex(0), Corner::Vertex(0), Corner::Vertex(1)],
        [
            Corner::Point([0., 0., 0.]),
            Corner::Point([0.1, 0., 0.]),
            Corner::Point([0.2, 0., 0.]),
        ],
        [Corner::Vertex(99), Corner::Vertex(0), Corner::Vertex(1)],
    ] {
        assert!(
            mesh.draw_triangle(Layer::Body, corners, Some([0., 0., 1.]), true, 7)
                .is_err()
        );
        assert_eq!(mesh, snapshot);
    }
    // Shadow faces ignore colour and the limits count both halves.
    let mut shadow = Mesh::default();
    shadow
        .draw_triangle(
            Layer::Shadow,
            [
                Corner::Point([0.1, 0., 0.]),
                Corner::Point([0.5, 0., 0.]),
                Corner::Point([0.3, 0., 0.4]),
            ],
            Some([0., 1., 0.]),
            false,
            9,
        )
        .unwrap();
    assert_eq!(shadow.triangles[0].color, 0.into());
    assert!(outward(&shadow, 0)[1] > 0.);
    let mut full = Mesh {
        vertices: shadow.vertices.clone(),
        triangles: vec![shadow.triangles[0]; record::MAX_SHADOW_TRIANGLES - 1],
    };
    let corners = [
        Corner::Point([0.1, 0., 1.]),
        Corner::Point([0.5, 0., 1.]),
        Corner::Point([0.3, 0., 1.4]),
    ];
    let snapshot = full.clone();
    assert!(
        full.draw_triangle(Layer::Shadow, corners, Some([0., 1., 0.]), true, 0)
            .is_err()
    );
    assert_eq!(full, snapshot);
    full.draw_triangle(Layer::Shadow, corners, Some([0., 1., 0.]), false, 0)
        .unwrap();
}

#[test]
fn typed_triangles_face_away_from_the_middle_of_the_body() {
    // A box-like body from -1 to 1 along X and Z, 0 to 1 high.
    let mut mesh = Mesh {
        vertices: vec![[-1., 0., -1.], [1., 1., 1.]],
        triangles: vec![],
    };
    let side = [[1., 0.2, -0.3], [1., 0.8, 0.3], [1., 0.2, 0.3]];
    let away = mesh.away_from_middle(&side).unwrap();
    assert!(away[0] > 0.9 && away[1].abs() < 0.1, "{away:?}");
    assert_eq!(mesh.away_from_middle(&[[0., 0.5, 0.]; 3]), None);
    assert_eq!(
        Mesh::default().away_from_middle(&[[0., 1., 0.]; 3]),
        Some([0., 1., 0.]),
        "an empty mesh measures from the car's origin"
    );
    // Any direction works, not only view axes: wound either way, the face
    // turns to the side `toward` points at.
    for corners in [side, [side[0], side[2], side[1]]] {
        let mut m = mesh.clone();
        let added = m
            .draw_triangle(
                Layer::Hd,
                corners.map(Corner::Point),
                Some([0.7, 0.7, 0.]),
                false,
                3,
            )
            .unwrap();
        assert!(outward(&m, added[0])[0] > 0.);
    }
    let corners = [
        Corner::Vertex(0),
        Corner::Point([0.5, 0., -1.]),
        Corner::Vertex(1),
    ];
    assert_eq!(mesh.corner_position(&corners[0]), Some([-1., 0., -1.]));
    assert_eq!(mesh.corner_position(&corners[1]), Some([0.5, 0., -1.]));
    assert_eq!(mesh.corner_position(&Corner::Vertex(9)), None);
    mesh.draw_triangle(Layer::Hd, corners, None, false, 3)
        .unwrap();
    assert_eq!(mesh.vertices.len(), 3, "typed points become vertices");
}

#[test]
fn splitting_an_edge_halves_its_triangles_in_place() {
    let quad = |light| Mesh {
        vertices: vec![[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.]],
        triangles: vec![
            Triangle {
                v: [0, 1, 2],
                color: 4.into(),
                light,
            },
            Triangle {
                v: [0, 2, 3],
                color: 5.into(),
                light: Default::default(),
            },
        ],
    };
    let mut mesh = quad(car_hd::Light::Headlight);
    let before = [0, 1].map(|t| outward(&mesh, t));
    let m = mesh.split_edge(Layer::Body, 2, 0).unwrap();
    assert_eq!(m, 4);
    assert_eq!(mesh.vertices[4], [0.5, 0.5, 0.]);
    assert_eq!(mesh.triangles.len(), 4);
    assert_eq!(
        mesh.triangles.iter().map(|t| t.color).collect::<Vec<_>>(),
        [4, 4, 5, 5].map(Into::into),
        "halves keep their colour and draw position"
    );
    assert_eq!(mesh.triangles[1].light, car_hd::Light::Headlight);
    for t in 0..4 {
        assert!(!mesh.degenerate(t));
        let n = outward(&mesh, t);
        assert!(n[2] * before[t / 2][2] > 0., "winding is kept");
    }
    // Boundary edges split only their one triangle; limits and stale or
    // unused edges are refused without changes.
    let mut mesh = quad(Default::default());
    mesh.split_edge(Layer::Body, 0, 1).unwrap();
    assert_eq!(mesh.triangles.len(), 3);
    let snapshot = mesh.clone();
    assert!(mesh.split_edge(Layer::Body, 1, 3).is_err());
    assert!(mesh.split_edge(Layer::Body, 0, 9).is_err());
    let mut tiny = Mesh {
        vertices: vec![[0., 0., 0.], [0.005, 0., 0.], [0., 1., 0.]],
        triangles: vec![snapshot.triangles[0]],
    };
    tiny.triangles[0].v = [0, 1, 2];
    assert!(tiny.split_edge(Layer::Body, 0, 1).is_err());
    assert_eq!(mesh, snapshot);
    let mut shadow = quad(Default::default());
    shadow.triangles = vec![shadow.triangles[0]; record::MAX_SHADOW_TRIANGLES];
    assert!(shadow.split_edge(Layer::Shadow, 0, 1).is_err());
}

#[test]
fn deleting_vertices_removes_their_triangles_and_compacts() {
    let mut mesh = Mesh {
        vertices: vec![[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.]],
        triangles: vec![
            Triangle {
                v: [0, 1, 2],
                color: 4.into(),
                light: Default::default(),
            },
            Triangle {
                v: [0, 2, 3],
                color: 5.into(),
                light: Default::default(),
            },
        ],
    };
    let map = mesh.delete_vertices(&[1]);
    assert_eq!(map, vec![Some(0), None, Some(1), Some(2)]);
    assert_eq!(mesh.triangles.len(), 1);
    assert_eq!(mesh.triangles[0].v, [0, 1, 2]);
    assert_eq!(mesh.vertices.len(), 3);
}

#[test]
fn names_are_cp1252_and_at_most_twelve_characters() {
    let mut record = record::blank("Car").unwrap();
    record::set_name(&mut record, "Señor Ž").unwrap();
    assert_eq!(record::name(&record), "Señor Ž");
    assert!(record::set_name(&mut record, "Thirteen chars").is_err());
    assert!(record::set_name(&mut record, "日本").is_err());
    assert!(record::set_name(&mut record, "  ").is_err());
    assert_eq!(record::name(&record), "Señor Ž");
}

#[test]
fn blank_cars_are_valid_for_the_game() {
    let mut doc = Document::new().unwrap();
    let bytes = pack::write(&doc, &palette()).unwrap();
    let game = game_car::decode_pack(&bytes).unwrap();
    game[0].validate_handling().unwrap();
    game[0].validate_visual().unwrap();
    assert!(
        problems::check(&doc, bytes.len())
            .iter()
            .all(|p| p.severity == Severity::Warning)
    );
    let car = doc.cars[0].clone();
    doc.insert_cars(1, vec![car.duplicate()]).unwrap();
    assert_eq!(doc.cars.len(), 2);
}

#[test]
fn rest_height_follows_the_collision_box_not_the_wheels() {
    let mut car = stock().cars[0].clone();
    let sink = crate::physics::vehicle::REST_SINK;
    assert_eq!(
        record::rest_height(&car.record),
        Some(record::hitbox(&car.record)[1] - sink)
    );
    let wheels: Vec<_> = (0..4).map(|i| record::wheel(&car.record, i)).collect();
    record::set_hitbox(&mut car.record, [1.5, 1.4, 1.8]);
    assert_eq!(record::rest_height(&car.record), Some(1.4 - sink));
    assert!((0..4).all(|i| record::wheel(&car.record, i) == wheels[i]));
    for invalid in [0., -1., f32::NAN] {
        record::set_hitbox(&mut car.record, [1.5, invalid, 1.8]);
        assert_eq!(record::rest_height(&car.record), None);
    }
}

#[test]
fn fitting_the_box_rests_every_stock_car_on_its_tyres() {
    let doc = stock();
    for car in &doc.cars {
        let name = record::name(&car.record);
        let wheels: Vec<_> = (0..4)
            .map(|i| record::wheel(&car.record, i))
            .filter(|w| w.radius > 0.)
            .collect();
        let vertices = record::body(&car.record).vertices;
        let mut fitted = car.record.clone();
        record::set_hitbox(&mut fitted, record::fitted_hitbox(&car.record).unwrap());
        let [x, _, z] = record::hitbox(&fitted);
        let lowest = if wheels.is_empty() {
            vertices.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min)
        } else {
            wheels
                .iter()
                .map(|w| w.position[1] - w.radius)
                .fold(f32::INFINITY, f32::min)
        };
        let gap = record::rest_height(&fitted).unwrap() + lowest;
        assert!(
            gap.abs() < 1e-6,
            "{name}: lowest point rests {gap} above ground"
        );
        assert!(
            wheels
                .iter()
                .all(|w| w.position[0].abs() + w.radius <= x && w.position[2].abs() + w.radius <= z)
                && vertices.iter().all(|p| p[0].abs() <= x && p[2].abs() <= z),
            "{name}: box {x} x {z} misses part of the car"
        );
    }
}

#[test]
fn fitting_the_box_refuses_cars_that_cannot_rest_on_it() {
    let mut raised = stock().cars[0].record.clone();
    for i in 0..4 {
        let mut w = record::wheel(&raised, i);
        w.position[1] = 1.;
        record::set_wheel(&mut raised, i, w);
    }
    assert!(record::fitted_hitbox(&raised).is_err());
    let mut empty = record::blank("Empty").unwrap();
    for i in 0..4 {
        let mut w = record::wheel(&empty, i);
        w.radius = 0.;
        record::set_wheel(&mut empty, i, w);
    }
    assert!(record::fitted_hitbox(&empty).is_err());
}

#[test]
fn problems_report_shadow_count_mass_and_hitbox_errors() {
    let mut car = stock().cars[5].clone();
    let mut shadow = record::shadow(&car.record);
    while shadow.vertices.len() < 11 {
        shadow.vertices.push([0.1, 0.2, 0.3]);
    }
    record::set_shadow(&mut car.record, &shadow).unwrap();
    record::set_field(&mut car.record, record::Field::Performance(5), 0.);
    record::set_hitbox(&mut car.record, [1., 0., 1.]);
    let found = problems::check_car(&car);
    for target in [
        Target::Layer(Layer::Shadow),
        Target::Physics,
        Target::Hitbox,
    ] {
        assert!(
            found
                .iter()
                .any(|p| p.target == target && p.severity == Severity::Error),
            "{target:?}: {found:?}"
        );
    }
    let usage = problems::usage(&car);
    assert!(
        usage
            .iter()
            .any(|u| u.label == "Shadow vertices (physics)" && u.over())
    );
}

#[test]
fn history_edits_are_atomic_and_bounded() {
    let mut history = History::new(stock());
    assert!(!history.dirty());
    let id = history.document.cars[0].id;
    let failed: Result<()> = history.edit(|doc| {
        record::set_field(
            &mut doc.car_mut(id).unwrap().record,
            record::Field::Grip(0),
            9.,
        );
        anyhow::bail!("refused")
    });
    assert!(failed.is_err());
    assert!(!history.dirty() && !history.can_undo());
    for i in 0..40 {
        history
            .edit(|doc| {
                record::set_field(
                    &mut doc.car_mut(id).unwrap().record,
                    record::Field::Grip(0),
                    i as f32,
                );
                Ok(())
            })
            .unwrap();
    }
    let mut steps = 0;
    while history.can_undo() {
        history.undo();
        steps += 1;
    }
    assert_eq!(steps, HISTORY_LIMIT);
    history.redo();
    assert!(history.dirty());
}

#[test]
fn moving_cars_keeps_relative_order() {
    let mut doc = stock();
    let ids: Vec<u64> = doc.cars.iter().map(|c| c.id).collect();
    doc.move_cars(&[ids[3], ids[1]], Some(ids[0]));
    let now: Vec<u64> = doc.cars.iter().map(|c| c.id).collect();
    assert_eq!(&now[..3], &[ids[1], ids[3], ids[0]]);
    doc.move_cars(&[ids[0]], None);
    assert_eq!(doc.cars.last().unwrap().id, ids[0]);
    assert!(doc.delete_cars(&ids).is_err());
}

#[test]
fn generated_bodies_decode_with_palette_indices() {
    let colors = game_car::decode_palette(include_bytes!(
        "../../../../assets/palettes/RR/ReverseRally.pal"
    ))
    .unwrap();
    let mut car = stock().cars[1].clone();
    car.create_hd().unwrap();
    let Some(Hd::Authored(a)) = &car.hd else {
        panic!()
    };
    let bytes = glb::encode_body(a, &colors).unwrap();
    // Palette indices are authoritative regardless of RGB.
    let model = car_hd::decode_glb(&bytes, &Overrides::default().entry()).unwrap();
    assert!(
        model
            .paints
            .iter()
            .all(|p| matches!(p, car_hd::Paint::Palette(_)))
    );
}

#[test]
fn textured_import_save_and_light_overrides_preserve_the_original_glb_and_pixels() {
    let bytes = include_bytes!("../../../../fixtures/hd-car-textured.glb");
    let mut doc = stock();
    let imported = Imported::new(
        Arc::from(bytes.as_slice()),
        Overrides::default(),
        doc.cars[0].appearance(),
        Some("textured.glb".into()),
    )
    .unwrap();
    let expected = imported.model.texture.clone();
    doc.cars[0].hd = Some(Hd::Imported(imported));
    doc.cars[0]
        .set_lights(&[0], car_hd::Light::Headlight)
        .unwrap();
    let saved = pack::write(&doc, &palette()).unwrap();
    let reopened = pack::read(&saved).unwrap();
    assert_eq!(pack::write(&reopened, &palette()).unwrap(), saved);
    let Some(Hd::Imported(imported)) = &reopened.cars[0].hd else {
        panic!()
    };
    assert_eq!(&*imported.bytes, bytes);
    assert_eq!(imported.model.texture, expected);
    let game = game_car::decode_pack(&saved).unwrap();
    assert_eq!(game[0].hd.as_ref().unwrap().texture, expected);
    assert_eq!(
        game[0].hd.as_ref().unwrap().lights.get(&0),
        Some(&car_hd::Light::Headlight)
    );
}

#[test]
fn imported_style_edits_restore_source_defaults_and_invalidate_changed_bytes() {
    let doc = stock();
    let bytes = include_bytes!("../../../../fixtures/hd-car-textured.glb");
    let imported = Imported::new(
        Arc::from(bytes.as_slice()),
        Overrides {
            wheel_style: Some(car_hd::WheelStyle::Cylinder),
            head_style: Some(car_hd::HeadStyle::Custom),
            ..Default::default()
        },
        doc.cars[0].appearance(),
        None,
    )
    .unwrap();
    let changed = imported.with_overrides(Overrides::default()).unwrap();
    assert_eq!(changed.model.wheel_style, car_hd::WheelStyle::Sphere);
    assert_eq!(changed.model.head_style, car_hd::HeadStyle::Sphere);
    assert_eq!(changed.model.texture, imported.model.texture);
    assert_eq!(imported.model.wheel_style, car_hd::WheelStyle::Cylinder);
    assert_eq!(imported.model.head_style, car_hd::HeadStyle::Custom);
    let mut corrupt = changed.clone();
    Arc::make_mut(&mut corrupt.bytes)[0] = 0;
    assert!(
        corrupt
            .with_overrides(Overrides {
                wheel_style: Some(car_hd::WheelStyle::Cylinder),
                ..Default::default()
            })
            .is_err()
    );
}

#[test]
fn authored_wheel_dimensions_and_rim_survive_undo_export_and_reopening() {
    use car_hd::{RimStyle, WheelRadius, WheelRim, WheelWidth};
    let mut doc = stock();
    doc.cars[1].create_hd().unwrap();
    let record = doc.cars[1].record.clone();
    let radii = [Some(0.51), Some(0.51), Some(0.45), None];
    let widths = [Some(0.3), Some(0.3), None, Some(0.35)];
    let rim = WheelRim {
        style: RimStyle::Disc,
        size: 0.7,
        color: 4,
        hole: Some(0.25),
    };
    let mut history = History::new(doc);
    history
        .edit(|d| d.cars[1].set_hd_wheel_radii(radii))
        .unwrap();
    assert!(
        history
            .edit(|d| d.cars[1].set_hd_wheel_radii([Some(0.), None, None, None]))
            .is_err()
    );
    assert_eq!(history.document.cars[1].hd_wheel_radii(), radii);
    history
        .edit(|d| d.cars[1].set_hd_wheel_widths(widths))
        .unwrap();
    history
        .edit(|d| d.cars[1].set_hd_wheel_rim(Some(rim)))
        .unwrap();
    for invalid in [
        Some(WheelRim { size: 0., ..rim }),
        Some(WheelRim { size: 1.5, ..rim }),
        Some(WheelRim {
            hole: Some(0.7),
            ..rim
        }),
        Some(WheelRim {
            hole: Some(0.),
            ..rim
        }),
    ] {
        assert!(
            history
                .edit(|d| d.cars[1].set_hd_wheel_rim(invalid))
                .is_err()
        );
    }
    assert!(
        history
            .edit(|d| d.cars[1].set_hd_wheel_widths([Some(-1.), None, None, None]))
            .is_err()
    );
    assert_eq!(history.document.cars[1].hd_wheel_rim(), Some(rim));
    history.undo();
    assert_eq!(history.document.cars[1].hd_wheel_rim(), None);
    assert_eq!(history.document.cars[1].hd_wheel_widths(), widths);
    history.undo();
    assert_eq!(history.document.cars[1].hd_wheel_widths(), [None; 4]);
    history.undo();
    assert_eq!(history.document.cars[1].hd_wheel_radii(), [None; 4]);
    for _ in 0..3 {
        history.redo();
    }
    let doc = &history.document;
    assert_eq!(doc.cars[1].record, record);
    let saved = pack::write(doc, &palette()).unwrap();
    let reopened = pack::read(&saved).unwrap();
    let Some(Hd::Authored(a)) = &reopened.cars[1].hd else {
        panic!("reopens as an editable body")
    };
    assert_eq!(a.wheel_radius, Some(WheelRadius::Each(radii)));
    assert_eq!(a.wheel_width, Some(WheelWidth::Each(widths)));
    assert_eq!(a.wheel_rim, Some(rim));
    assert_eq!(reopened.cars[1].hd, doc.cars[1].hd);
    assert_eq!(pack::write(&reopened, &palette()).unwrap(), saved);
    let game = game_car::decode_pack(&saved).unwrap();
    assert_eq!(game[1].definition.raw, record.raw);
    let model = game[1].hd.as_ref().unwrap();
    assert_eq!(
        (model.wheel_width, model.wheel_rim),
        (Some(WheelWidth::Each(widths)), Some(rim))
    );
    assert_eq!(model.wheel_radius, Some(WheelRadius::Each(radii)));
    assert_eq!(*model, *reopened.cars[1].hd_model().unwrap());
    // The GLB carries the wheel settings on its scene root.
    let (manifest, payload, _) = car_hd::envelope(&saved[STOCK.len()..]).unwrap();
    assert!(manifest.models[0].wheel_radius.is_none());
    assert!(manifest.models[0].wheel_width.is_none() && manifest.models[0].wheel_rim.is_none());
    let (gltf, _) = glb_document(payload);
    assert_eq!(
        gltf["nodes"][0]["extras"]["rr_wheel_radius"],
        serde_json::json!([0.51, 0.51, 0.45, null])
    );
    assert_eq!(
        gltf["nodes"][0]["extras"]["rr_wheel_width"],
        serde_json::json!([0.3, 0.3, null, 0.35])
    );
    assert_eq!(
        gltf["nodes"][0]["extras"]["rr_wheel_rim"],
        serde_json::json!({"style":"disc","size":0.7,"color":4,"hole":0.25})
    );
    // Exports for other tools keep them on their new root and attach back.
    let exported = glb::export_body(a, &palette()).unwrap();
    let back = glb::import(&exported, &Overrides::default()).unwrap();
    assert_eq!(back.wheel_radius, Some(WheelRadius::Each(radii)));
    assert_eq!(
        (back.wheel_width, back.wheel_rim),
        (Some(WheelWidth::Each(widths)), Some(rim))
    );
    // Clearing every override restores the standard wheels.
    let mut car = reopened.cars[1].clone();
    car.set_hd_wheel_radii([None; 4]).unwrap();
    car.set_hd_wheel_widths([None; 4]).unwrap();
    car.set_hd_wheel_rim(Some(WheelRim {
        style: RimStyle::None,
        ..rim
    }))
    .unwrap();
    let Some(Hd::Authored(a)) = &car.hd else {
        panic!()
    };
    assert_eq!(a.wheel_radius, None);
    assert_eq!((a.wheel_width, a.wheel_rim), (None, None));
}

#[test]
fn imported_wheel_overrides_keep_the_glb_intact_and_reset_to_its_defaults() {
    use car_hd::{RimStyle, WheelRadius, WheelRim, WheelWidth};
    let mut doc = stock();
    doc.cars[0].hd = Some(imported(&doc.cars[0]));
    let radii = [Some(0.5), Some(0.5), None, None];
    let widths = [Some(0.25), Some(0.25), None, None];
    let rim = WheelRim {
        color: 29,
        ..WheelRim::default()
    };
    doc.cars[0].set_hd_wheel_radii(radii).unwrap();
    doc.cars[0].set_hd_wheel_widths(widths).unwrap();
    doc.cars[0].set_hd_wheel_rim(Some(rim)).unwrap();
    let saved = pack::write(&doc, &palette()).unwrap();
    let reopened = pack::read(&saved).unwrap();
    let Some(Hd::Imported(m)) = &reopened.cars[0].hd else {
        panic!("expected imported")
    };
    assert_eq!(&*m.bytes, GLB);
    assert_eq!(m.overrides.wheel_radius, Some(WheelRadius::Each(radii)));
    assert_eq!(reopened.cars[0].hd_wheel_radii(), radii);
    assert_eq!(m.overrides.wheel_width, Some(WheelWidth::Each(widths)));
    assert_eq!(m.overrides.wheel_rim, Some(rim));
    assert_eq!(reopened.cars[0].hd_wheel_widths(), widths);
    assert_eq!(reopened.cars[0].hd_wheel_rim(), Some(rim));
    let (manifest, _, _) = car_hd::envelope(&saved[STOCK.len()..]).unwrap();
    assert_eq!(
        serde_json::to_value(&manifest.models[0]).unwrap()["wheel_rim"],
        serde_json::json!({"style":"disc","size":0.6f32,"color":29})
    );
    let model = game_car::decode_pack(&saved).unwrap()[0]
        .hd
        .clone()
        .unwrap();
    assert_eq!(model.wheel_radius, Some(WheelRadius::Each(radii)));
    assert_eq!(
        (model.wheel_width, model.wheel_rim),
        (Some(WheelWidth::Each(widths)), Some(rim))
    );

    // A GLB with its own wheel settings. Overrides replace them, resets
    // restore them, and clearing stores explicit defaults over them.
    let mut car = stock().cars[0].clone();
    car.create_hd().unwrap();
    let Some(Hd::Authored(a)) = &mut car.hd else {
        panic!()
    };
    a.wheel_radius = Some(WheelRadius::Each([Some(0.5), None, None, None]));
    a.wheel_width = Some(WheelWidth::All(0.2));
    a.wheel_rim = Some(WheelRim::default());
    let bytes = glb::encode_body(a, &palette()).unwrap();
    car.hd = Some(Hd::Imported(
        Imported::new(bytes.into(), Overrides::default(), car.appearance(), None).unwrap(),
    ));
    assert_eq!(car.hd_wheel_widths(), [Some(0.2); 4]);
    assert_eq!(car.hd_wheel_rim(), Some(WheelRim::default()));
    car.set_hd_wheel_radii([Some(0.55), Some(0.55), None, None])
        .unwrap();
    assert_eq!(car.hd_wheel_radii()[0], Some(0.55));
    car.set_hd_wheel_widths([Some(0.3), Some(0.3), Some(0.2), Some(0.2)])
        .unwrap();
    car.set_hd_wheel_rim(Some(rim)).unwrap();
    assert_eq!(car.hd_wheel_widths()[0], Some(0.3));
    assert_eq!(car.hd_wheel_rim(), Some(rim));
    car.reset_hd_wheel_radii().unwrap();
    assert_eq!(car.hd_wheel_radii()[0], Some(0.5));
    car.reset_hd_wheel_widths().unwrap();
    car.reset_hd_wheel_rim().unwrap();
    assert_eq!(car.hd_wheel_widths(), [Some(0.2); 4]);
    assert_eq!(car.hd_wheel_rim(), Some(WheelRim::default()));
    // No rim over a GLB rim is an explicit none in the manifest.
    car.set_hd_wheel_rim(None).unwrap();
    assert_eq!(car.hd_wheel_rim(), None);
    let Some(Hd::Imported(m)) = &car.hd else {
        panic!()
    };
    assert_eq!(m.overrides.wheel_rim.unwrap().style, RimStyle::None);
    // Default widths over GLB widths: each wheel as wide as its drawn radius.
    car.set_hd_wheel_widths([None; 4]).unwrap();
    let radii = car.hd_wheel_radii();
    let expected: [Option<f32>; 4] = std::array::from_fn(|w| {
        let sd = record::wheel(&car.record, w).radius;
        (sd > 0.).then(|| radii[w].unwrap_or(sd))
    });
    assert_eq!(car.hd_wheel_widths(), expected);
    assert_eq!(car.hd_wheel_widths()[0], Some(0.5));
    car.set_hd_wheel_radii([None; 4]).unwrap();
    let sd =
        std::array::from_fn(|w| Some(record::wheel(&car.record, w).radius).filter(|&r| r > 0.));
    assert_eq!(car.hd_wheel_radii(), sd);
}
