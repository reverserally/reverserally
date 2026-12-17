use super::*;

fn encode(doc: &Value, bin: &[u8]) -> Vec<u8> {
    let mut json = serde_json::to_vec(doc).unwrap();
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
fn large_authoring_hierarchies_and_metadata_obey_only_triangle_and_file_caps() {
    let (_, entry) = tests::fixture();
    let raw = tests::GLB;
    let n = u32::from_le_bytes(raw[12..16].try_into().unwrap()) as usize;
    let mut doc: Value = serde_json::from_slice(&raw[20..20 + n]).unwrap();
    doc["accessors"][0]["count"] = 3.into();
    doc["accessors"][1]["count"] = 3.into();
    let material = doc["materials"][0].clone();
    doc["materials"] = serde_json::json!(vec![material; 257]);
    let accessor = doc["accessors"][0].clone();
    doc["accessors"]
        .as_array_mut()
        .unwrap()
        .extend(vec![accessor; 1024]);
    let view = doc["bufferViews"][0].clone();
    doc["bufferViews"]
        .as_array_mut()
        .unwrap()
        .extend(vec![view; 1024]);
    let mut primitive = doc["meshes"][0]["primitives"][0].clone();
    primitive["material"] = 256.into();
    doc["meshes"] = serde_json::json!(vec![
        serde_json::json!({"primitives":vec![primitive.clone();65]});
        130
    ]);
    doc["nodes"] = serde_json::json!(
        (0..2000)
            .map(|i| if i == 1999 {
                serde_json::json!({"mesh":129,"translation":[101,0,0]})
            } else {
                serde_json::json!({"children":[i+1]})
            })
            .collect::<Vec<_>>()
    );
    doc["scenes"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"nodes":[]}));
    doc["extras"] = serde_json::json!({"notes":"x".repeat(600*1024)});
    assert_eq!(
        decode_glb(&encode(&doc, &raw[28 + n..]), &entry)
            .unwrap()
            .indices
            .len(),
        65 * 3
    );
    doc["meshes"][129]["primitives"] = serde_json::json!(vec![primitive.clone(); MAX_TRIANGLES]);
    assert_eq!(
        decode_glb(&encode(&doc, &raw[28 + n..]), &entry)
            .unwrap()
            .indices
            .len(),
        MAX_TRIANGLES * 3
    );
    doc["meshes"][129]["primitives"]
        .as_array_mut()
        .unwrap()
        .push(primitive);
    assert!(decode_glb(&encode(&doc, &raw[28 + n..]), &entry).is_err());
}

#[test]
fn source_vertex_count_and_indices_are_not_artificially_capped() {
    let (_, entry) = tests::fixture();
    let count = 20000;
    let mut bin = Vec::new();
    for i in 0..count {
        for f in [i as f32 / 123.4567, 0., 1.] {
            bin.extend(f.to_le_bytes());
        }
    }
    let offset = bin.len();
    for i in [19997u32, 19998, 19999] {
        bin.extend(i.to_le_bytes());
    }
    let doc = serde_json::json!({"asset":{"version":"2.0"},"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],"buffers":[{"byteLength":bin.len()}],"bufferViews":[{"buffer":0,"byteLength":offset},{"buffer":0,"byteOffset":offset,"byteLength":12}],"accessors":[{"bufferView":0,"componentType":5126,"type":"VEC3","count":count},{"bufferView":1,"componentType":5125,"type":"SCALAR","count":3}]});
    let model = decode_glb(&encode(&doc, &bin), &entry).unwrap();
    assert_eq!(model.vertices.len(), 3);
    // glTF's +X is the model's left: record space mirrors it and re-winds.
    assert_eq!(model.indices, vec![0, 2, 1]);
    assert_eq!(model.vertices[0][0], -(19997.0_f32 / 123.4567));
}

#[test]
fn large_manifest_and_many_cars_have_no_additional_pack_geometry_budget() {
    let (source, entry) = tests::fixture();
    let mut legacy = 1344u32.to_le_bytes().to_vec();
    legacy.extend(257u32.to_le_bytes());
    for _ in 0..257 {
        legacy.extend_from_slice(&source[8..8 + 1344]);
    }
    let models = (0..257)
        .map(|car_index| Entry {
            car_index,
            ..entry.clone()
        })
        .collect();
    let manifest = Manifest { models };
    assert!(serde_json::to_vec(&manifest).unwrap().len() > 64 * 1024);
    let pack = append(&legacy, &manifest, tests::GLB).unwrap();
    assert!(
        super::super::car::decode_pack(&pack)
            .unwrap()
            .iter()
            .all(|car| car.hd.is_some() && car.hd_warning.is_none())
    );
    assert_eq!(envelope(&pack[legacy.len()..]).unwrap().0.models.len(), 257);
}

#[test]
fn hd_models_share_the_complete_car_file_size_budget() {
    let (legacy, mut first) = tests::fixture();
    let raw = tests::GLB;
    let n = u32::from_le_bytes(raw[12..16].try_into().unwrap()) as usize;
    let mut doc: Value = serde_json::from_slice(&raw[20..20 + n]).unwrap();
    // Unused buffer bytes exceed former per-model caps without extra geometry.
    let mut bin = raw[28 + n..].to_vec();
    bin.resize(5 * 1024 * 1024, 0);
    doc["buffers"][0]["byteLength"] = bin.len().into();
    let glb = encode(&doc, &bin);
    first.payload_length = glb.len();
    first.payload_sha256 = sha256(&glb);
    let mut payload = glb;
    *bin.last_mut().unwrap() = 1;
    let second_glb = encode(&doc, &bin);
    let car = super::super::car::decode_pack(&legacy).unwrap().remove(1);
    let second = Entry {
        car_index: 1,
        appearance_sha256: appearance_hash(&car),
        payload_offset: payload.len(),
        payload_length: second_glb.len(),
        payload_sha256: sha256(&second_glb),
        ..first.clone()
    };
    payload.extend(second_glb);
    let mut bytes = append(
        &legacy,
        &Manifest {
            models: vec![first, second],
        },
        &payload,
    )
    .unwrap();
    assert!(bytes.len() > 10 * 1024 * 1024);
    let cars = super::super::car::decode_pack(&bytes).unwrap();
    assert!(cars[0].hd.is_some() && cars[1].hd.is_some());
    assert!(cars.iter().all(|car| car.hd_warning.is_none()));
    bytes.resize(MAX_PACK_BYTES, 0x5a); // Opaque trailer consumes the same budget.
    assert!(
        super::super::car::decode_pack(&bytes).unwrap()[1]
            .hd
            .is_some()
    );
    bytes.push(0);
    assert!(super::super::car::decode_pack(&bytes).is_err());
}
