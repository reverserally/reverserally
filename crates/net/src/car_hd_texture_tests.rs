use crate::assets::car_hd::*;
use serde_json::Value;
use std::collections::BTreeSet;
pub(crate) const SYNTHETIC_GLB: &[u8] = include_bytes!("../../../fixtures/hd-car-synthetic.glb");
pub(crate) fn fixture() -> (Vec<u8>, Entry) {
    let pack = include_bytes!("../../../assets/cars/RR/ReverseRally.car").to_vec();
    let car = crate::assets::car::decode_pack(&pack).unwrap().remove(0);
    let entry = Entry {
        car_index: 0,
        appearance_sha256: appearance_hash(&car),
        payload_offset: 0,
        payload_length: SYNTHETIC_GLB.len(),
        payload_sha256: crate::assets::sha256(SYNTHETIC_GLB),
        palette_materials: std::collections::BTreeMap::new(),
        triangle_lights: Default::default(),
        wheel_style: None,
        head_style: None,
        wheel_radius: None,
        wheel_width: None,
        wheel_rim: None,
        replace_wheels: false,
        replace_head: false,
    };
    (pack, entry)
}
const GLB: &[u8] = include_bytes!("../../../fixtures/hd-car-textured.glb");

fn edited(change: impl FnOnce(&mut Value, &mut Vec<u8>)) -> Vec<u8> {
    let n = u32::from_le_bytes(GLB[12..16].try_into().unwrap()) as usize;
    let mut doc: Value = serde_json::from_slice(&GLB[20..20 + n]).unwrap();
    let mut bin = GLB[28 + n..].to_vec();
    change(&mut doc, &mut bin);
    let mut json = serde_json::to_vec(&doc).unwrap();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let mut out = b"glTF".to_vec();
    out.extend(2u32.to_le_bytes());
    out.extend(((28 + json.len() + bin.len()) as u32).to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(json);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(bin);
    out
}
#[test]
fn embedded_atlas_preserves_uvs_paint_parts_and_opaque_pixels() {
    let mut entry = fixture().1;
    entry.triangle_lights.insert(4, Light::BrakeLight);
    let mut model = decode_glb(GLB, &entry).unwrap();
    assert_eq!(model.texcoords.len(), 12);
    assert_eq!(model.texcoords[0], [0., 0.]);
    assert_eq!(model.texcoords[2], [1., 1.]);
    assert!(model.texcoords[4..8].iter().all(|uv| *uv == [0.; 2]));
    assert_eq!(model.textured, BTreeSet::from([0, 1, 4, 5]));
    assert_eq!(model.paints[2], Paint::Palette(4));
    let texture = model.texture.as_ref().unwrap();
    assert_eq!(
        (texture.width, texture.height, texture.mip_count()),
        (2, 2, 2)
    );
    assert_eq!(
        &texture.pixels[..16],
        &[
            255, 255, 255, 255, 255, 0, 0, 255, 0, 0, 255, 255, 0, 0, 0, 255
        ]
    );
    assert_eq!(&texture.pixels[16..], &[188, 137, 188, 255]);
    assert_eq!(texture.sample([0.1, 0.1]), [1.; 3]);
    assert_eq!(texture.sample([0.9, 0.1]), [1., 0., 0.]);
    assert_eq!(texture.sample([-1., 1.1]), [0., 0., 1.]);
    let saved = serde_json::to_value(&model).unwrap();
    assert!(saved["texture"]["mip_rgba_hex"].is_string());
    let restored: Model = serde_json::from_value(saved.clone()).unwrap();
    assert_eq!(serde_json::to_value(&restored).unwrap(), saved);
    model.select_parts(false, false);
    assert_eq!(model.textured, BTreeSet::from([0, 1]));
    assert!(model.lights.is_empty());
    model.validate().unwrap();
}
#[test]
fn textured_models_roundtrip_without_source_through_shared_storage_recording_and_lan() {
    let model = decode_glb(GLB, &fixture().1).unwrap();
    let mut roster = vec![
        crate::session::Driver {
            hd_model: Some(model.clone()),
            ..Default::default()
        };
        2
    ];
    let table = storage::intern(&mut roster).unwrap();
    assert_eq!(table.len(), 1);
    storage::validate(&roster, &table).unwrap();
    let compact = serde_json::json!({"roster":roster,"hd_models":table});
    let binary = crate::recording::encode_value(&compact).unwrap();
    assert_eq!(crate::recording::decode_value(&binary).unwrap(), compact);
    let visual = crate::assets::visual::Car {
        hd_model_id: roster[0].hd_model_id.clone(),
        ..Default::default()
    };
    let resolved = storage::resolve(&visual, &table).unwrap();
    assert_eq!(resolved.hd_model, Some(model));
    let launch = crate::lan::Presentation {
        launch: crate::session::Launch {
            metadata: crate::car_hd_storage_tests::tests::metadata(roster, table),
            visuals: [("Player".to_owned(), resolved)].into(),
            track: Default::default(),
            controls: None,
        },
        payload: Default::default(),
    };
    let packet = crate::lan::Packet::new(crate::lan::Message::Welcome {
        phase: crate::lan::Phase::Ready,
        revision: 1,
        driver: None,
        checkpoint: None,
        launch: Some(Box::new(launch.clone())),
        metadata: serde_json::json!({}),
        schema: serde_json::json!({}),
        assets: vec![],
        hz: 30,
    });
    let bytes = crate::lan::transport::encode(packet).unwrap();
    let packet =
        crate::lan::transport::decode(&bytes[4..], crate::lan::transport::Peer::Host, false)
            .unwrap();
    let crate::lan::Message::Welcome {
        launch: received, ..
    } = packet.message
    else {
        panic!()
    };
    assert_eq!(*received.unwrap(), launch);
}
#[test]
fn malformed_unsupported_and_missing_texture_inputs_are_rejected() {
    for variant in 0..17 {
        let bytes = edited(|doc, bin| match variant {
            0 => doc["images"][0]["uri"] = "anything.png".into(),
            1 => doc["images"][0]["mimeType"] = "image/jpeg".into(),
            2 => doc["images"][0]["bufferView"] = 999.into(),
            3 => doc["bufferViews"][3]["byteLength"] = u64::MAX.into(),
            4 => {
                doc["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["texCoord"] =
                    1.into()
            }
            5 => {
                doc["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["extensions"] =
                    serde_json::json!({"KHR_texture_transform":{}})
            }
            6 => {
                doc["meshes"][0]["primitives"][0]["attributes"]
                    .as_object_mut()
                    .unwrap()
                    .remove("TEXCOORD_0");
            }
            7 => doc["accessors"][1]["count"] = 3.into(),
            8 => doc["samplers"][0]["wrapS"] = 0.into(),
            9 => doc["samplers"][0]["minFilter"] = 1.into(),
            10 => doc["materials"][0]["alphaMode"] = "BLEND".into(),
            11 => {
                let second = doc["images"][0].clone();
                doc["images"].as_array_mut().unwrap().push(second);
            }
            12 => doc["materials"][0]["normalTexture"] = serde_json::json!({"index":0}),
            13 => {
                let p = doc["bufferViews"][1]["byteOffset"].as_u64().unwrap() as usize;
                bin[p..p + 4].copy_from_slice(&f32::NAN.to_le_bytes());
            }
            14 => {
                let p = doc["bufferViews"][3]["byteOffset"].as_u64().unwrap() as usize;
                bin[p] = 0;
            }
            15 => doc["textures"][0]["source"] = 2.into(),
            _ => {
                doc["materials"][0]["pbrMetallicRoughness"]["baseColorFactor"] =
                    serde_json::json!([1, 1, 1, 0.5])
            }
        });
        assert!(
            decode_glb(&bytes, &fixture().1).is_err(),
            "variant {variant}"
        );
    }
}
#[test]
fn stored_texture_bounds_and_old_observation_models_are_validated() {
    let model = decode_glb(GLB, &fixture().1).unwrap();
    for variant in 0..6 {
        let mut bad = model.clone();
        match variant {
            0 => bad.texture.as_mut().unwrap().width = 1025,
            1 => {
                bad.texture.as_mut().unwrap().pixels.pop();
            }
            2 => bad.texcoords.pop().map(|_| ()).unwrap(),
            3 => {
                bad.textured.insert(99);
            }
            4 => bad.texcoords[0] = [f32::INFINITY, 0.],
            _ => bad.texture = None,
        }
        assert!(bad.validate().is_err(), "variant {variant}");
    }
    let old = decode_glb(SYNTHETIC_GLB, &fixture().1).unwrap();
    let value = serde_json::to_value(&old).unwrap();
    assert!(
        value.get("texture").is_none()
            && value.get("texcoords").is_none()
            && value.get("textured").is_none()
    );
    serde_json::from_value::<Model>(value)
        .unwrap()
        .validate()
        .unwrap();
}

#[test]
fn png_dimensions_mips_and_linear_filtering_are_bounded_and_colour_correct() {
    use std::io::Cursor;
    let png = |width, height, pixels| {
        let image = image::RgbaImage::from_raw(width, height, pixels).unwrap();
        let mut out = Cursor::new(Vec::new());
        image.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    };
    let base = vec![255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255];
    let texture =
        texture::Texture::decode_png(&png(3, 1, base.clone()), texture::Sampler::default())
            .unwrap();
    assert_eq!(texture.mip_count(), 2);
    assert_eq!(&texture.pixels[..12], &base);
    assert_eq!(&texture.pixels[12..], &[213, 213, 213, 255]);
    assert!(
        texture::Texture::decode_png(
            &png(1025, 1, vec![255; 1025 * 4]),
            texture::Sampler::default()
        )
        .is_err()
    );
    let mut model = decode_glb(GLB, &fixture().1).unwrap();
    let texture = model.texture.as_mut().unwrap();
    texture.sampler.mag_filter = 9729;
    let sampled = texture.sample([0.5, 0.25]).map(texture::srgb);
    assert_eq!(sampled, [255, 188, 188]);
}
#[test]
fn mirrored_nodes_keep_uv_seams_and_palette_tinted_textures() {
    let bytes = edited(|doc, _| {
        doc["nodes"][0]["scale"] = serde_json::json!([-1, 1, 1]);
    });
    let mut entry = fixture().1;
    entry.palette_materials.insert(0, 0);
    let model = decode_glb(&bytes, &entry).unwrap();
    // The mirrored node cancels the glTF-to-record mirror: no re-winding.
    assert_eq!(&model.indices[..3], &[0, 1, 2]);
    assert_eq!(
        &model.texcoords[..4],
        &[[0., 0.], [1., 0.], [1., 1.], [0., 1.]]
    );
    assert_eq!(model.paints[0], Paint::Palette(0));
    assert!(model.textured.contains(&0));
    assert_eq!(model.vertices[0], [-1., 0., -1.]);
}
