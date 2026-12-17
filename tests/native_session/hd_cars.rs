use super::*;
use reverserally_game::assets::{car, car_hd, sha256};

fn detailed_glb(colour: f32) -> Vec<u8> {
    let count = car_hd::MAX_TRIANGLES * 3;
    let mut bin = Vec::new();
    for i in 0..count {
        for v in [
            i as f32 / 12345.67,
            (i % 3) as f32 / 7.123456,
            (i % 7) as f32 / 19.12345,
        ] {
            bin.extend(v.to_le_bytes());
        }
    }
    let normal_offset = bin.len();
    for _ in 0..count {
        for v in glam::Vec3::new(0.1234567, 0.7654321, 0.3456789)
            .normalize()
            .to_array()
        {
            bin.extend(v.to_le_bytes());
        }
    }
    let doc = json!({
        "asset":{"version":"2.0"}, "scene":0, "scenes":[{"nodes":[0]}],
        "nodes":[{"mesh":0}], "meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1},"material":0}]}],
        "materials":[{"pbrMetallicRoughness":{"baseColorFactor":[colour,0.1234567,0.7654321,1]}}],
        "buffers":[{"byteLength":bin.len()}],
        "bufferViews":[{"buffer":0,"byteLength":normal_offset},{"buffer":0,"byteOffset":normal_offset,"byteLength":normal_offset}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":count,"type":"VEC3"},{"bufferView":1,"componentType":5126,"count":count,"type":"VEC3"}]
    });
    let mut json = serde_json::to_vec(&doc).unwrap();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let mut glb = b"glTF".to_vec();
    glb.extend(2u32.to_le_bytes());
    glb.extend(((28 + json.len() + bin.len()) as u32).to_le_bytes());
    glb.extend((json.len() as u32).to_le_bytes());
    glb.extend(b"JSON");
    glb.extend(json);
    glb.extend((bin.len() as u32).to_le_bytes());
    glb.extend(b"BIN\0");
    glb.extend(bin);
    glb
}

#[test]
fn twenty_four_distinct_hd_cars_survive_large_session_checkpoint_and_replay() {
    let f = Fixture::new();
    let original = fs::read(f.0.join("test.car")).unwrap();
    let appearance = car_hd::appearance_hash(&car::decode_pack(&original).unwrap()[0]);
    let mut pack = 1344u32.to_le_bytes().to_vec();
    pack.extend(24u32.to_le_bytes());
    for _ in 0..24 {
        pack.extend_from_slice(&original[8..8 + 1344]);
    }
    let mut payload = Vec::new();
    let mut entries = Vec::new();
    for i in 0..24 {
        let glb = detailed_glb((i + 1) as f32 / 25.);
        entries.push(car_hd::Entry {
            car_index: i,
            appearance_sha256: appearance.clone(),
            payload_offset: payload.len(),
            payload_length: glb.len(),
            payload_sha256: sha256(&glb),
            palette_materials: Default::default(),
            triangle_lights: Default::default(),
            wheel_style: None,
            head_style: None,
            wheel_radius: None,
            wheel_width: None,
            wheel_rim: None,
            replace_wheels: false,
            replace_head: false,
        });
        payload.extend(glb);
    }
    let enhanced = hd_pack::append(&pack, &car_hd::Manifest { models: entries }, &payload).unwrap();
    assert!(enhanced.len() < car::MAX_PACK_BYTES);
    assert!(
        car::decode_pack(&enhanced)
            .unwrap()
            .iter()
            .all(|c| c.hd.is_some() && c.hd_warning.is_none())
    );
    fs::write(f.0.join("test.car"), enhanced).unwrap();
    let roster: Vec<_> = (0..24)
        .map(|i| json!({"car":"test.car","car_index":i,"controller":"ai","skill":100}))
        .collect();
    session::write_new(&f.0.join("roster-hd.json"), &roster).unwrap();
    session::write_new(&f.0.join("settings-hd.json"), &expanded_settings(0, 0)).unwrap();
    let s = Session::new(
        &json!({
            "roster":f.0.join("roster-hd.json"),
            "track":f.0.join("test.trk"),
            "palette":f.0.join("test.pal"),
            "settings_file":f.0.join("settings-hd.json"),
            "no_scenery":true
        }),
        &f.0,
    )
    .unwrap();
    let table = &s.metadata.hd_models;
    assert_eq!(table.len(), 24);
    // Sized as the JSON tree that identities hash: every model is as large
    // as the triangle limit admits.
    assert!(serde_json::to_vec(&json!(**table)).unwrap().len() > 24 * car_hd::MAX_TRIANGLES * 80);
    assert!(
        s.metadata
            .roster
            .iter()
            .all(|r| r.hd_model_id.is_some() && r.hd_warning.is_none())
    );
    let checkpoint = s.checkpoint().unwrap();
    let saved = f.0.join("large-hd-checkpoint.rrcp");
    checkpoint.write_new(&saved).unwrap();
    let binary = checkpoint.encode().unwrap();
    assert_eq!(session::Checkpoint::decode(&binary).unwrap(), checkpoint);
    assert!(
        checkpoint.write_new(&saved).is_err(),
        "replaced a checkpoint"
    );
    // Earlier builds' JSON checkpoints and damaged files are rejected.
    let earlier = f.0.join("json-checkpoint.rrcp");
    fs::write(&earlier, serde_json::to_vec(&json!({"schema": 1})).unwrap()).unwrap();
    let error = session::Checkpoint::read(&earlier).unwrap_err().to_string();
    assert!(
        error.contains("Not a checkpoint from this build"),
        "{error}"
    );
    let mut bytes = fs::read(&saved).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    let damaged = f.0.join("damaged-checkpoint.rrcp");
    fs::write(&damaged, bytes).unwrap();
    let error = session::Checkpoint::read(&damaged).unwrap_err().to_string();
    assert!(error.contains("checksum differs"), "{error}");
    fs::remove_file(f.0.join("test.car")).unwrap();
    fs::remove_file(f.0.join("test.trk")).unwrap();
    let restored =
        Session::from_checkpoint(session::Checkpoint::read(&saved).unwrap(), &json!({})).unwrap();
    assert_eq!(restored.metadata.hd_models, *table);
    assert_eq!(
        serde_json::to_value(persistence::capture(&restored.world)).unwrap(),
        serde_json::to_value(persistence::capture(&s.world)).unwrap()
    );
    let (launch, _) = restored.launch(&json!({"no_scenery":true})).unwrap();
    for id in &restored.world.ids {
        let visual =
            car_hd::storage::resolve(launch.visual(id).unwrap(), &launch.metadata.hd_models)
                .unwrap();
        assert_eq!(
            visual.hd_model.unwrap().indices.len(),
            car_hd::MAX_TRIANGLES * 3
        );
    }
}

/// The game refuses a textured model while textures are switched off, and
/// its car draws SD; with them on, the same pack shows the model.
#[test]
fn textured_models_follow_the_texture_switch() {
    let glb: &[u8] = include_bytes!("../../fixtures/hd-car-textured.glb");
    let f = Fixture::new();
    let pack = fs::read(f.0.join("test.car")).unwrap();
    let source = car::decode_pack(&pack).unwrap().remove(0);
    let entry = car_hd::Entry {
        car_index: 0,
        appearance_sha256: car_hd::appearance_hash(&source),
        payload_offset: 0,
        payload_length: glb.len(),
        payload_sha256: sha256(glb),
        palette_materials: Default::default(),
        triangle_lights: Default::default(),
        wheel_style: None,
        head_style: None,
        wheel_radius: None,
        wheel_width: None,
        wheel_rim: None,
        replace_wheels: false,
        replace_head: false,
    };
    assert_eq!(car_hd::decode_glb(glb, &entry).is_ok(), car_hd::TEXTURES);
    let manifest = car_hd::Manifest {
        models: vec![entry],
    };
    let enhanced = hd_pack::append(&pack, &manifest, glb).unwrap();
    let cars = car::decode_pack(&enhanced).unwrap();
    assert_eq!(cars[0].definition.raw, source.definition.raw);
    if car_hd::TEXTURES {
        assert!(cars[0].hd_warning.is_none());
        assert!(cars[0].hd.as_ref().unwrap().texture.is_some());
    } else {
        assert!(cars[0].hd.is_none());
        let warning = cars[0].hd_warning.as_deref().unwrap();
        assert!(warning.contains("cannot carry a texture"), "{warning}");
    }
    // An untextured model is unaffected by the switch.
    let plain: &[u8] = include_bytes!("../../fixtures/hd-car-synthetic.glb");
    let mut plain_manifest = manifest;
    plain_manifest.models[0].payload_length = plain.len();
    plain_manifest.models[0].payload_sha256 = sha256(plain);
    let cars = car::decode_pack(&hd_pack::append(&pack, &plain_manifest, plain).unwrap()).unwrap();
    assert!(cars[0].hd.is_some() && cars[0].hd_warning.is_none());
}
