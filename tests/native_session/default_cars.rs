//! Contracts for the shipped original pack, independent of its authoring script.
use super::*;
use reverserally_game::{
    assets::{car, car_hd},
    car_editor,
    recording::Schema,
};

const PACK: &[u8] = include_bytes!("../../assets/cars/RR/ReverseRally.car");
const NAMES: [&str; 8] = [
    "Marshal", "Pip", "Manta", "Arrow", "Bracken", "Dune", "Vireo", "Hammer",
];

#[test]
fn original_pack_models_fit_budgets_and_round_trip_through_editor() {
    let cars = car::decode_pack(PACK).unwrap();
    assert_eq!(cars.len(), NAMES.len());
    let doc = car_editor::pack::read(PACK).unwrap();
    let palette =
        car::decode_palette(include_bytes!("../../assets/palettes/RR/ReverseRally.pal")).unwrap();
    let saved = car_editor::pack::write(&doc, &palette).unwrap();
    let reread = car::decode_pack(&saved).unwrap();
    for ((car, reopened), name) in cars.iter().zip(&reread).zip(NAMES) {
        assert_eq!(car.name, name);
        assert!(car.hd_warning.is_none(), "{name}: {:?}", car.hd_warning);
        assert_eq!(car.definition, reopened.definition);
        assert_eq!(json!(car.hd), json!(reopened.hd));
        let d = &car.definition;
        assert!(d.raw[0xbc] <= 30 && d.raw[0xbe] <= 120);
        assert!(d.raw[0xbd] <= 10);
        let hd = car.hd.as_ref().unwrap();
        hd.validate().unwrap();
        // The HD layer is a flat-coloured body of at most 128 triangles. The
        // game draws the wheels and the driver's head, so neither is counted.
        assert!(hd.indices.len() / 3 <= 128, "{name}");
        assert!(hd.parts.iter().all(|&p| p == car_hd::Part::Body), "{name}");
        assert_eq!(hd.wheel_style, car_hd::WheelStyle::Cylinder);
        assert_eq!(hd.head_style, car_hd::HeadStyle::Sphere);
        assert!(hd.texture.is_none() && hd.textured.is_empty(), "{name}");
        assert_eq!(
            hd.wheel_radius,
            match name {
                "Pip" => Some(car_hd::WheelRadius::All(0.39)),
                "Hammer" => Some(car_hd::WheelRadius::All(0.51)),
                _ => None,
            },
            "{name}"
        );
        let (size, color, hole, front, rear) = match name {
            "Marshal" => (0.49, 222, Some(0.17), 0.39, 0.50),
            "Pip" => (0.60, 24, None, 0.27, 0.27),
            "Manta" => (0.72, 166, Some(0.23), 0.31, 0.34),
            "Arrow" => (0.515, 19, Some(0.19), 0.32, 0.38),
            "Bracken" => (0.65, 177, Some(0.16), 0.31, 0.31),
            "Dune" => (0.45, 166, Some(0.22), 0.38, 0.50),
            "Vireo" => (0.71, 231, Some(0.29), 0.26, 0.31),
            "Hammer" => (0.54, 235, Some(0.18), 0.35, 0.46),
            _ => unreachable!(),
        };
        assert_eq!(
            hd.wheel_rim,
            Some(car_hd::WheelRim {
                style: car_hd::RimStyle::Disc,
                size,
                color,
                hole,
            }),
            "{name}"
        );
        assert_eq!(
            hd.wheel_width.unwrap().each(),
            [front, front, rear, rear].map(Some),
            "{name}"
        );
        // Wings on these two take the driver's secondary colour.
        assert_eq!(
            hd.paints.contains(&car_hd::Paint::Palette(4)),
            matches!(name, "Arrow" | "Bracken"),
            "{name}"
        );
        assert!(hd.paints.contains(&car_hd::Paint::Palette(0)), "{name}");
        assert_eq!(
            hd.lights.values().any(|&l| l == car_hd::Light::Headlight),
            !matches!(name, "Marshal" | "Arrow"),
            "{name}"
        );
        assert_eq!(
            hd.lights.values().any(|&l| l == car_hd::Light::BrakeLight),
            matches!(name, "Pip" | "Bracken" | "Vireo" | "Hammer"),
            "{name}"
        );
        for triangle in hd.indices.as_chunks::<3>().0 {
            let [a, b, c] =
                std::array::from_fn(|i| glam::Vec3::from_array(hd.vertices[triangle[i] as usize]));
            assert!((b - a).cross(c - a).length_squared() > 1e-16, "{name}");
        }
    }
}

// Keep one request per world comparison, including the single-tick turn at 120.
fn driving_batches(ids: &[String]) -> Vec<Value> {
    (0..500)
        .step_by(50)
        .map(|start| {
            let frames: Vec<_> = (start..start + 50)
                .map(|tick| {
                    let input = [
                        u8::from(tick < 400),
                        u8::from((400..450).contains(&tick)),
                        u8::from(tick == 120 || (200..270).contains(&tick)),
                        u8::from((300..340).contains(&tick)),
                    ];
                    ids.iter()
                        .enumerate()
                        .map(|(i, id)| {
                            let keys = if i == 0 { input } else { [0; 4] };
                            (id.clone(), json!(keys))
                        })
                        .collect::<serde_json::Map<_, _>>()
                })
                .collect();
            json!({"controls": frames})
        })
        .collect()
}

#[test]
fn original_pack_hd_and_sd_preserve_complete_worlds_and_checkpoint_continuation() {
    let f = Fixture::new();
    fs::write(f.0.join("enhanced.car"), PACK).unwrap();
    fs::write(f.0.join("plain.car"), &PACK[..8 + NAMES.len() * 1344]).unwrap();
    let mut actual_buf = Vec::new();
    let mut other_buf = Vec::new();
    for (index, name) in NAMES.iter().enumerate() {
        let options = |file: &str| {
            json!({"car":f.0.join(file),"car_index":index,"track":f.0.join("test.trk"),
                "palette":f.0.join("test.pal"),"settings_file":f.0.join("settings.json"),"no_scenery":true})
        };
        let enhanced = Session::new(&options("enhanced.car"), &f.0).unwrap();
        let plain = Session::new(&options("plain.car"), &f.0).unwrap();
        let batches = driving_batches(&enhanced.world.ids);
        let schema = Schema::new(&enhanced.world);
        for (material, wetness) in [(2, 0.), (2, 1.), (12, 0.), (40, 0.)] {
            let mut hd = enhanced.clone();
            let mut sd = plain.clone();
            for s in [&mut hd, &mut sd] {
                s.world.material.fill(material);
                s.world.wetness = wetness;
            }
            actual_buf = schema
                .capture_into(&hd.world, &Value::Null, actual_buf)
                .unwrap();
            other_buf = schema
                .capture_into(&sd.world, &Value::Null, other_buf)
                .unwrap();
            assert_eq!(actual_buf, other_buf);
            let mut resumed = None;
            let initial = hd.world.cars[0].state.vec(0x58);
            for (window, input) in batches.iter().enumerate() {
                let id = window as u64 + 1;
                request(&mut hd, id, "step", input.clone()).unwrap();
                request(&mut sd, id, "step", input.clone()).unwrap();
                if let Some(s) = &mut resumed {
                    request(s, id - 5, "step", input.clone()).unwrap();
                }
                let elapsed = id * 50;
                assert_eq!(hd.world.tick, elapsed);
                if elapsed == 250 {
                    resumed = Some(
                        Session::from_checkpoint(hd.checkpoint().unwrap(), &json!({})).unwrap(),
                    );
                }
                let tick = elapsed - 1;
                actual_buf = schema
                    .capture_into(&hd.world, &Value::Null, actual_buf)
                    .unwrap();
                other_buf = schema
                    .capture_into(&sd.world, &Value::Null, other_buf)
                    .unwrap();
                assert_eq!(
                    actual_buf, other_buf,
                    "{name}, surface {material}, wetness {wetness}, tick {tick}"
                );
                if let Some(s) = &resumed {
                    other_buf = schema
                        .capture_into(&s.world, &Value::Null, other_buf)
                        .unwrap();
                    assert_eq!(actual_buf, other_buf, "{name}: resumed");
                }
            }
            let final_position = hd.world.cars[0].state.vec(0x58);
            assert!(final_position.into_iter().all(f32::is_finite), "{name}");
            let distance = (final_position[0] - initial[0]).hypot(final_position[2] - initial[2]);
            assert!(distance > 1., "{name} did not drive on surface {material}");
        }
    }
}
