use crate::assets::gr2::*;
use crate::assets::track::Track;
use crate::physics::{
    persistence,
    records::Definition,
    terrain::Heightmap,
    world::{Participant, StartingGrid, World},
};
use std::io::Cursor;

#[test]
fn force_object_style_overrides_only_gr2_tracks_without_rewriting_assets() {
    use crate::{
        settings::ForceObjectStyle as Style,
        track_editor::{Defaults, Document, Layer, Record},
    };
    let mut doc = Document::create(&Default::default()).unwrap();
    for (i, (kind, style)) in [(73, 0), (77, 1), (44, 6), (80, 0)].into_iter().enumerate() {
        doc.put_record(
            Layer::Objects,
            i,
            &Record {
                kind,
                style,
                values: vec![30. + i as f32 * 30., 70., 37.],
            },
        )
        .unwrap();
    }
    // The authored track for each object mode, encoded, decoded and built once:
    // a forced style must read exactly like the track authored in that mode.
    let encoded = [false, true].map(|gr1| {
        doc.set_defaults(Defaults {
            use_gr1_objects: gr1,
            ..Default::default()
        })
        .unwrap();
        doc.encode().unwrap()
    });
    let world = |track: &Track| {
        World::construct(
            track,
            &[participant()],
            0,
            Default::default(),
            0,
            None,
            false,
        )
        .unwrap()
    };
    let primitives = |t: &Track| {
        let g = t.gr2.as_ref().unwrap();
        t.objects
            .iter()
            .enumerate()
            .skip(g.grid_slots)
            .map(|(i, o)| {
                let (p, a) = t.pose(i);
                (o.kind, o.auxiliary, p, a)
            })
            .collect::<Vec<_>>()
    };
    let expected = encoded.each_ref().map(|bytes| {
        let track = Track::decode(bytes).unwrap();
        (track.course_sha256(), world(&track), primitives(&track))
    });
    for (authored, bytes) in [false, true].into_iter().zip(&encoded) {
        for style in [Style::Off, Style::Gr1, Style::Gr2] {
            let forced = Track::decode_with_object_style(bytes, style).unwrap();
            let (course, authored_world, authored_primitives) =
                &expected[usize::from(style.use_gr1(authored))];
            assert_eq!(forced.raw, *bytes);
            assert_eq!(forced.course_sha256(), *course);
            crate::assert_same_fields!(world(&forced), authored_world);
            assert_eq!(primitives(&forced), *authored_primitives);
        }
    }
    let original = include_bytes!("../../../assets/tracks/RR/kaward.trk");
    let expected = Track::decode(original).unwrap().decoded_value();
    for style in [Style::Off, Style::Gr1, Style::Gr2] {
        assert_eq!(
            Track::decode_with_object_style(original, style)
                .unwrap()
                .decoded_value(),
            expected
        );
    }
}

#[test]
fn gr1_object_mode_keeps_styles_and_complete_world_through_restore_and_regeneration() {
    use crate::{
        physics::step,
        track_editor::{Defaults, Document, Layer, Record},
    };
    let mut document = Document::create(&Default::default()).unwrap();
    document
        .set_defaults(Defaults {
            use_gr1_objects: true,
            ..Default::default()
        })
        .unwrap();
    // Cover recolours, roof, scaled trees, a stump, wide bridges and an unmatched GR2 object.
    for (i, (kind, style)) in [
        (44, 1),
        (73, 0),
        (74, 2),
        (77, 1),
        (31, 2),
        (32, 1),
        (90, 1),
        (91, 2),
        (93, 2),
        (80, 1),
        (46, 3),
    ]
    .into_iter()
    .enumerate()
    {
        document
            .put_record(
                Layer::Objects,
                i,
                &Record {
                    kind,
                    style,
                    values: vec![20. + (i % 5) as f32 * 25., 40. + (i / 5) as f32 * 40., 90.],
                },
            )
            .unwrap();
    }
    let track = Track::decode(&document.encode().unwrap()).unwrap();
    let grid = track.gr2.as_ref().unwrap().grid_slots;
    assert_eq!(track.objects[grid].kind, 10);
    assert_eq!(track.objects[grid].auxiliary, 1);
    assert_eq!(track.objects[grid + 9].kind, 208);
    assert_eq!(track.objects[grid + 10].kind, 36);
    let mut world = World::construct(
        &track,
        &[participant()],
        0,
        Default::default(),
        0,
        None,
        false,
    )
    .unwrap();
    let template = world.clone();
    let mut restored = persistence::restore_binary(&template, world.fields()).unwrap();
    let mut regenerated = world.clone();
    for _ in 0..50 {
        let controls = [[true, false, false, false]];
        let event = step::advance_observed(&mut world, &controls, None).unwrap();
        step::advance_observed(&mut restored, &controls, Some(&event.decisions)).unwrap();
        step::advance(&mut regenerated, &controls).unwrap();
        crate::assert_same_fields!(world, restored);
        crate::assert_same_fields!(world, regenerated);
    }
    let image = crate::recording::Schema::new(&world)
        .capture(&world, &serde_json::Value::Null)
        .unwrap();
    assert!(!image.is_empty());
    let mut native = document;
    native.set_defaults(Defaults::default()).unwrap();
    let other = World::construct(
        &Track::decode(&native.encode().unwrap()).unwrap(),
        &[participant()],
        0,
        Default::default(),
        0,
        None,
        false,
    )
    .unwrap();
    assert!(
        persistence::restore_binary(&other, world.fields()).is_err(),
        "A different object mode must reject continuation"
    );
}

#[test]
fn gr1_single_car_uses_the_same_interpolated_material_physics_as_a_field() {
    use crate::physics::step;
    let track = Track::decode(include_bytes!("../../../assets/tracks/RR/kaward.trk")).unwrap();
    let roster: Vec<_> = crate::physics::world::IDS[..4]
        .iter()
        .map(|&id| {
            let mut p = participant();
            p.id = id.into();
            // Distinct endpoints expose a coarse lookup in either roster mode.
            for i in 0..14 {
                p.car.definition.set(0x2c + i * 4, 0.6 + i as f32 * 0.1);
                p.car.definition.set(0x64 + i * 4, 0.05 + i as f32 * 0.01);
            }
            p
        })
        .collect();
    let solo =
        World::construct(&track, &roster[..1], 0, Default::default(), 0, None, false).unwrap();
    let field = World::construct(&track, &roster, 0, Default::default(), 0, None, false).unwrap();
    for id in [2, 9, 12, 17, 21, 25, 26, 29] {
        let mut solo = solo.clone();
        let mut field = field.clone();
        for world in [&mut solo, &mut field] {
            world.hotlap = true; // Isolate grip/slowdown from body contacts.
            world.material = vec![id; world.material.len()].into();
        }
        for _ in 0..30 {
            step::advance(&mut solo, &[[true, false, false, false]]).unwrap();
            let mut controls = [[false; 4]; 4];
            controls[0] = [true, false, false, false];
            step::advance(&mut field, &controls).unwrap();
            assert_eq!(solo.cars[0].state, field.cars[0].state, "material {id}");
        }
    }
}

#[test]
fn native_gr2_preserves_authored_surface_patterns_and_complete_world_on_restore() {
    use crate::physics::{land, persistence, step};
    assert_eq!(
        &crate::track_editor::SURFACE_NAMES[2..8],
        &["Grass", "Gravel", "Sand", "Mud", "Snow", "Ice"]
    );
    let normalized = [0, 1, 2, 3, 6, 4, 7, 8, 12, 9, 11, 10, 13, 14];
    let expected = [2, 1, 8, 16, 20, 15, 24, 27, 0, 28, 36, 32, 28, 28];
    assert_eq!(crate::terrain_data::GR2_SURFACES, normalized);
    // Audit every named surface against distinct car coefficients, including
    // both tarmac levels and every paint's shared Kerb endpoint. Both wheel
    // grip and body slowdown must select the same intended surface.
    let mut definition = Definition::default();
    for i in 0..14 {
        definition.set(0x2c + i * 4, i as f32 * 42.);
        definition.set(0x64 + i * 4, i as f32 * 42. + 1.);
    }
    let grip = [
        49., 42., 126., 210., 294., 168., 378., 420., 0., 462., 462., 462., 462., 462.,
    ];
    let mut track = Track::decode(fixture()).unwrap();
    // Include every authored surface and frequent grass/gravel boundaries.
    // Their material identity must survive at every pixel, independent of seed.
    for (i, cell) in track.land.iter_mut().enumerate() {
        *cell = normalized[i % normalized.len()];
    }
    for seed in [0, 1234] {
        let (material, state) = land::generate(&track.land, seed).unwrap();
        assert_eq!(state, seed);
        assert!(
            material
                .iter()
                .enumerate()
                .all(|(i, &v)| v == expected[i % expected.len()])
        );
        for (source, &material) in material[..expected.len()].iter().enumerate() {
            for (base, offset) in [(0x2c, 0.), (0x64, 1.)] {
                assert_eq!(
                    crate::physics::surfaces::coefficient(&definition, material, base).unwrap(),
                    grip[source] + offset,
                    "GR2 source {source}, coefficient base {base:#x}"
                );
            }
        }
    }
    let mut world = World::construct(
        &track,
        &[participant()],
        0,
        Default::default(),
        0,
        None,
        false,
    )
    .unwrap();
    let mut restored = persistence::restore_binary(&world, world.fields()).unwrap();
    for _ in 0..20 {
        let controls = [[true, false, false, false]];
        step::advance(&mut world, &controls).unwrap();
        step::advance(&mut restored, &controls).unwrap();
        crate::assert_same_fields!(world, restored);
    }
}

#[test]
fn camera_height_survives_gr2_decode_and_normalized_metadata() {
    for height in [0, 71, 100, 255] {
        let mut bytes = fixture().clone();
        bytes[95 + 5] = height;
        let mut track = Track::decode(&bytes).unwrap();
        assert_eq!(track.camera_height, height);
        assert_eq!(track.decoded_value()["camera_height"], height);
        track.reverse().unwrap();
        assert_eq!(track.camera_height, height);
        assert_eq!(track.raw, bytes);
    }
    let gr1 =
        std::fs::read(std::path::Path::new(env!("GAME_ROOT")).join("assets/tracks/RR/kaward.trk"))
            .unwrap();
    let track = Track::decode(&gr1).unwrap();
    assert_eq!(track.camera_height, 100);
    assert_eq!(track.decoded_value()["camera_height"], 100);
}

#[test]
fn camera_height_does_not_change_controls_or_complete_physics_world() {
    use crate::physics::step;
    let original = Track::decode(fixture()).unwrap();
    let mut neutral = original.clone();
    neutral.camera_height = 100;
    let mut shifted = neutral.clone();
    shifted.camera_height = 71;
    let p = participant();
    let mut a = World::construct(
        &neutral,
        std::slice::from_ref(&p),
        0,
        Default::default(),
        0,
        None,
        false,
    )
    .unwrap();
    let mut b = World::construct(&shifted, &[p], 0, Default::default(), 0, None, false).unwrap();
    for _ in 0..25 {
        crate::assert_same_fields!(a, b);
        let controls = [[true, false, false, true]];
        step::advance(&mut a, &controls).unwrap();
        step::advance(&mut b, &controls).unwrap();
    }
    crate::assert_same_fields!(a, b);
}

#[test]
fn gr2_terrain_reconstruction_is_rejected_before_tools_cache_or_work_even_when_renamed() {
    use crate::terrain_materials;
    use std::fs;
    let root = std::env::temp_dir().join(crate::profiles::new_id());
    fs::create_dir(&root).unwrap();
    let data = root.join("data");
    let cache = root.join("cache");
    let work = root.join("work");
    let tools = root.join("missing-tools");
    for name in ["native.track", "renamed.trk"] {
        let path = root.join(name);
        fs::write(&path, fixture()).unwrap();
        let error = terrain_materials::prepare(&path, &tools, &tools, &cache, &work).unwrap_err();
        assert!(
            error.to_string().contains("GR2 tracks use native 2048²"),
            "{error:#}"
        );
        assert_eq!(fs::read(&path).unwrap(), *fixture());
        assert!(!data.exists() && !cache.exists() && !work.exists());
    }
    let track = Track::decode(fixture()).unwrap();
    let Err(error) = terrain_materials::prepare_loaded(&data, &track.land, "native") else {
        panic!("GR2 land must be rejected");
    };
    assert!(error.to_string().contains("GR1 512² surface"), "{error:#}");
    assert!(terrain_materials::loading_progress().is_none());
    assert!(terrain_materials::load(&cache, &track.land).is_err());
    assert!(terrain_materials::load_available(&data, &track.land).is_err());
    assert!(!data.exists() && !cache.exists());
    fs::remove_dir_all(root).unwrap();
}

fn compressed(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    lzma_rs::lzma_compress_with_options(
        &mut Cursor::new(data),
        &mut out,
        &lzma_rs::compress::Options {
            unpacked_size: lzma_rs::compress::UnpackedSize::WriteToHeader(Some(data.len() as u64)),
        },
    )
    .unwrap();
    // Fixture input is at most 4 MiB, so every encoded match fits this dictionary.
    out[1..5].copy_from_slice(&(4u32 * 1024 * 1024).to_le_bytes());
    out[5..13].copy_from_slice(&(data.len() as u64).to_le_bytes());
    out
}

fn with_limiter_polygons(polygons: &[Vec<[f32; 2]>]) -> Vec<u8> {
    let mut bytes = fixture().clone();
    let start = 95
        + (0..4)
            .map(|i| u64::from_le_bytes(bytes[15 + i * 8..23 + i * 8].try_into().unwrap()) as usize)
            .sum::<usize>();
    let mut section = (polygons.len() as u32).to_le_bytes().to_vec();
    for polygon in polygons {
        section.push(polygon.len() as u8);
        section.extend(polygon.iter().flatten().flat_map(|f| f.to_le_bytes()));
    }
    bytes[47..55].copy_from_slice(&(section.len() as u64).to_le_bytes());
    bytes.splice(start..start + 4, section);
    bytes
}

/// Byte offset of the racing-line section in a GR2 track.
fn racing_section_start(bytes: &[u8]) -> usize {
    let preceding = (0..5)
        .map(|i| u64::from_le_bytes(bytes[15 + i * 8..23 + i * 8].try_into().unwrap()) as usize)
        .sum::<usize>();
    95 + preceding
}

/// The fixture with a 30 m square racing line wide enough for GR2 AI sessions.
fn with_square_racing_line() -> Vec<u8> {
    let mut bytes = fixture().clone();
    let start = racing_section_start(&bytes);
    let mut racing = 4u32.to_le_bytes().to_vec();
    for row in [
        [100.0f32, 100., 315., -6., 6.],
        [100., 130., 45., -6., 6.],
        [130., 130., 135., -6., 6.],
        [130., 100., 225., -6., 6.],
    ] {
        racing.extend(row.into_iter().flat_map(f32::to_le_bytes));
    }
    bytes[55..63].copy_from_slice(&(racing.len() as u64).to_le_bytes());
    bytes.splice(start..start + 4, racing);
    bytes
}

#[test]
fn gr2_pit_limit_geometry_import_reverse_and_validation() {
    let polygons = vec![
        vec![[100.12345, 100.], [130., 100.], [130., 120.], [100., 120.]],
        vec![[140., 100.], [150., 100.], [150., 120.]],
    ];
    let bytes = with_limiter_polygons(&polygons);
    let mut track = Track::decode(&bytes).unwrap();
    for reverse in [false, true] {
        if reverse {
            track.reverse().unwrap();
        }
        let actual: Vec<_> = track
            .gr2
            .as_ref()
            .unwrap()
            .limiter_polygons
            .iter()
            .map(|p| p.vertices().to_vec())
            .collect();
        assert_eq!(actual, polygons);
        assert_eq!(track.raw, bytes);
        assert_eq!(
            track.decoded_value()["limiter_polygons"],
            serde_json::json!(polygons)
        );
    }
    for polygon in [
        vec![[0., 0.]; 2],
        vec![[0., 0.]; 3],
        vec![[f32::INFINITY, 0.], [2., 0.], [0., 2.]],
    ] {
        assert!(Track::decode(&with_limiter_polygons(&[polygon])).is_err());
    }
    assert!(Track::decode(&with_limiter_polygons(&vec![polygons[1].clone(); 256])).is_err());
}

#[test]
fn gr2_pit_limit_uses_identical_gr1_physics_for_humans_ai_and_reverse() {
    use crate::physics::{
        ai_module::{self, AiModule},
        step,
    };
    for reverse in [false, true] {
        for (skill, module) in [
            (None, AiModule::Gr1),
            (Some(100), AiModule::Gr1),
            (Some(100), AiModule::Gr2),
        ] {
            let mut track = Track::decode(&with_limiter_polygons(&[vec![
                [1., 1.],
                [250., 1.],
                [250., 250.],
                [1., 250.],
            ]]))
            .unwrap();
            let g = track.gr2.as_mut().unwrap();
            g.racing = vec![[100., 100.], [100., 180.], [160., 180.], [160., 100.]];
            g.racing_guidance = vec![
                [0., -12., 12.],
                [90., -12., 12.],
                [180., -12., 12.],
                [270., -12., 12.],
            ];
            if reverse {
                track.reverse().unwrap();
            }
            let mut p = participant();
            p.skill = skill;
            let mut world =
                World::construct(&track, &[p], 0, Default::default(), 0, None, false).unwrap();
            ai_module::select(&mut world, &track, module).unwrap();
            assert_eq!(world.cars[0].state.raw[0xd8], 1, "spawn inside an area");
            let mut gr1 = world.clone();
            gr1.limiter_polygons = Vec::new().into();
            let keys = [[skill.is_none(), false, false, false]];
            // The whole track is one area, so the limiter state never changes:
            // one restore replayed with recorded decisions covers every tick.
            let mut restored = persistence::restore_binary(&world, world.fields()).unwrap();
            for _ in 0..40 {
                let events = step::advance_observed(&mut world, &keys, None).unwrap();
                step::advance_observed(&mut restored, &keys, Some(&events.decisions)).unwrap();
                crate::assert_same_fields!(world, restored);
                step::advance(&mut gr1, &keys).unwrap();
                // Every field except the polygons themselves must match.
                gr1.limiter_polygons = world.limiter_polygons.clone();
                crate::assert_same_fields!(
                    world,
                    gr1,
                    "polygon activation must reuse all GR1 force arithmetic"
                );
                gr1.limiter_polygons = Vec::new().into();
            }
            crate::physics::recovery::recover(&mut world, &[0]).unwrap();
            assert_eq!(
                world.cars[0].state.raw[0xd8], 1,
                "recovery inside keeps the area limiter"
            );
            world.limiter_polygons = vec![
                crate::pit_limits::Polygon::new(vec![[1., 1.], [5., 1.], [5., 5.], [1., 5.]])
                    .unwrap(),
            ]
            .into();
            crate::physics::recovery::recover(&mut world, &[0]).unwrap();
            assert_eq!(
                world.cars[0].state.raw[0xd8], 0,
                "teleport does not sweep through an area"
            );
        }
    }
}

#[test]
fn gr2_pit_limit_crossing_checkpoint_decisions_rewind_and_identity() {
    use crate::{
        physics::step,
        recording::{
            Schema,
            rewind::{Config, History},
        },
    };
    let track = Track::decode(&with_limiter_polygons(&[vec![
        [115., 112.],
        [130., 112.],
        [130., 114.],
        [115., 114.],
    ]]))
    .unwrap();
    let mut world = World::construct(
        &track,
        &[participant()],
        0,
        Default::default(),
        0,
        None,
        false,
    )
    .unwrap();
    world.cars[0].state.set_vec(0x64, [0., 0., 30.]);
    let schema = Schema::new(&world);
    let race = serde_json::json!({"test":"limiter"});
    let initial = schema.capture(&world, &race).unwrap();
    let mut history = History::new(Config::seconds(5), world.tick, initial.clone()).unwrap();
    let mut states = std::collections::BTreeSet::new();
    let keys = [[true, false, false, false]];
    let mut restored = persistence::restore_binary(&world, world.fields()).unwrap();
    for _ in 0..60 {
        let before = world.cars[0].state.raw[0xd8];
        let events = step::advance_observed(&mut world, &keys, None).unwrap();
        step::advance_observed(&mut restored, &keys, Some(&events.decisions)).unwrap();
        crate::assert_same_fields!(world, restored);
        let state = world.cars[0].state.raw[0xd8];
        if state != before {
            // Continue from a world saved on the tick the limiter changed.
            restored = persistence::restore_binary(&world, world.fields()).unwrap();
        }
        states.insert(state);
        history
            .push_world(world.tick, &schema, &world, &race)
            .unwrap();
    }
    assert_eq!(states, [0, 1].into_iter().collect());
    assert_eq!(world.cars[0].state.raw[0xd8], 0);
    history.seek(0).unwrap();
    assert_eq!(history.image(), initial);
    history.seek(world.tick).unwrap();
    assert_eq!(history.image(), schema.capture(&world, &race).unwrap());
    let mut changed = world.clone();
    changed.limiter_polygons = vec![
        crate::pit_limits::Polygon::new(vec![
            [116., 112.],
            [130., 112.],
            [130., 114.],
            [116., 114.],
        ])
        .unwrap(),
    ]
    .into();
    assert!(schema.capture(&changed, &race).is_err());
    assert!(persistence::restore_binary(&changed, world.fields()).is_err());
}
fn fixture() -> &'static Vec<u8> {
    static DATA: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        let mut sections: [Vec<u8>; 10] = std::array::from_fn(|_| Vec::new());
        sections[0] = vec![0, 57, 0, 0, 100, 0, 255, 0, 0, 0];
        sections[0].extend([0; 14]);
        sections[1].extend(8u32.to_le_bytes());
        for i in 0..8 {
            for f in [120.12345 + i as f32, 110.23456, 90.] {
                sections[1].extend(f.to_le_bytes());
            }
        }
        sections[2].extend(1u32.to_le_bytes());
        sections[2].push(10);
        for f in [20.12345f32, 30.23456, 135.] {
            sections[2].extend(f.to_le_bytes());
        }
        sections[2].push(0);
        sections[3].extend(2u32.to_le_bytes());
        for f in [50.125f32, 50., 90., 20.25, 100., 100.5, 0., 30.5] {
            sections[3].extend(f.to_le_bytes());
        }
        for i in [4, 5, 6] {
            sections[i].extend(0u32.to_le_bytes());
        }
        let mut land = vec![0; 2048 * 2048];
        land[2001 * 2048 + 1999] = 8; // One oil cell, smaller than a GR1 surface cell.
        land[2001 * 2048 + 2000] = 12; // Green tarmac.
        land[2001 * 2048 + 2001] = 13; // Blue tarmac.
        sections[7] = compressed(&land);
        let mut heights: Vec<u8> = (0..256 * 256).flat_map(|_| 0.8f32.to_le_bytes()).collect();
        heights[(201 * 256 + 199) * 4..(201 * 256 + 199) * 4 + 4]
            .copy_from_slice(&0.8123457f32.to_le_bytes());
        sections[8] = compressed(&heights);
        sections[9] = vec![1, 2, 3];
        let mut out = b"GR2TRK\x08".to_vec();
        out.extend(80u64.to_le_bytes());
        for s in &sections {
            out.extend((s.len() as u64).to_le_bytes());
        }
        for s in &sections {
            out.extend(s);
        }
        out
    })
}

#[test]
fn checkpoint_endpoints_can_extend_beyond_terrain_without_clipping() {
    let mut data = fixture().clone();
    let start = 95
        + data[15..39]
            .as_chunks::<8>()
            .0
            .iter()
            .map(|v| u64::from_le_bytes(*v) as usize)
            .sum::<usize>()
        + 4;
    for (i, value) in [2f32, 250., 0., 30.].into_iter().enumerate() {
        data[start + i * 4..start + i * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    let track = Track::decode(&data).unwrap();
    track.validate_handling().unwrap();
    assert_eq!(track.gr2.unwrap().gates[0], [2., 235., 2., 265.]);
    data[start..start + 4].copy_from_slice(&(-2f32).to_le_bytes());
    assert!(Track::decode(&data).is_err());
    data[start..start + 4].copy_from_slice(&2f32.to_le_bytes());
    for length in [0f32, 511., f32::INFINITY] {
        data[start + 12..start + 16].copy_from_slice(&length.to_le_bytes());
        assert!(Track::decode(&data).is_err());
    }
}

#[test]
fn unknown_surface_is_rejected_after_the_two_new_tarmac_colours() {
    let original = fixture();
    let mut sizes: Vec<_> = original[15..95]
        .as_chunks::<8>()
        .0
        .iter()
        .map(|b| u64::from_le_bytes(*b) as usize)
        .collect();
    let start = 95 + sizes[..7].iter().sum::<usize>();
    let end = start + sizes[7];
    let mut land = vec![0; 2048 * 2048];
    land[0] = 14; // Not a defined GR2 surface in the inspected build.
    let packed = compressed(&land);
    sizes[7] = packed.len();
    let mut data = original[..15].to_vec();
    for size in sizes {
        data.extend((size as u64).to_le_bytes());
    }
    data.extend(&original[95..start]);
    data.extend(packed);
    data.extend(&original[end..]);
    assert!(
        Track::decode(&data)
            .unwrap_err()
            .to_string()
            .contains("Unknown GR2 surface ID 14")
    );
}

#[test]
fn full_resolution_import_preserves_cells_float_bits_and_native_placements() {
    let t = Track::decode(fixture()).unwrap();
    t.validate_handling().unwrap();
    assert_eq!(t.land.len(), 2048 * 2048);
    assert_eq!(t.land[2001 * 2048 + 1999], 12);
    assert_eq!(t.land[2001 * 2048 + 1998], 0);
    assert_eq!(&t.land[2001 * 2048 + 2000..2001 * 2048 + 2002], &[13, 14]);
    assert_eq!(t.heights.len(), 256 * 256 * 4);
    assert_eq!(
        &t.heights[(201 * 256 + 199) * 4..(201 * 256 + 199) * 4 + 4],
        &0.8123457f32.to_le_bytes()
    );
    assert_eq!(t.objects.len(), 9); // Eight starts and one scenery record.
    assert_eq!(t.grid_slots(), 8);
    assert_eq!(t.decoded_value()["starts"].as_array().unwrap().len(), 8);
    let mut invalid_grid = t.clone();
    invalid_grid.objects[0].kind = 1;
    assert!(invalid_grid.validate_handling().is_err());
    assert_eq!(t.pose(0).0, [120.12345, 0., 110.23456]);
    assert_eq!(t.pose(8).0, [20.12345, 0., 30.23456]);
    assert_eq!(t.pose(8).1, 45f32.to_radians());
    assert_eq!(t.checkpoints_world()[1], [100., 85.25, 100., 115.75]);
    let h = Heightmap::new(&t.heights, 255.).unwrap();
    assert_eq!(h.height([199., 0., 201.], false), 0.8123457 * 18.);
    assert!(h.height([198., 0., 201.], false) > 12.75);
    let (point, normal) = h.query([199., 0., 201.]).unwrap();
    assert_eq!(point[1], 0.8123457 * 18.);
    assert!(normal[0] != 0. && normal[2] != 0. && normal[1] > 0.);
    for x in [0., 255., 300., -1.] {
        assert!(h.query([x, 0., x]).unwrap().1.iter().all(|v| v.is_finite()));
    }
    assert!(t.cleared_records().is_err());
    assert!(!t.records().available);
    let mut preview = fixture().clone();
    preview.push(4);
    preview[87..95].copy_from_slice(&4u64.to_le_bytes());
    assert_eq!(
        Track::decode(&preview).unwrap().course_sha256(),
        t.course_sha256()
    );
}

#[test]
fn malformed_container_compression_styles_and_heights_are_rejected() {
    for size in [0, 6, 7, 94, fixture().len() - 1] {
        assert!(Track::decode(&fixture()[..size]).is_err());
    }
    for (offset, value) in [(6, 9), (7, 79), (15, 255)] {
        let mut bytes = fixture().clone();
        bytes[offset] = value;
        assert!(Track::decode(&bytes).is_err());
    }
    let mut edge = fixture().clone();
    let section2 = 95
        + u64::from_le_bytes(edge[15..23].try_into().unwrap()) as usize
        + u64::from_le_bytes(edge[23..31].try_into().unwrap()) as usize;
    edge[section2 + 5..section2 + 9].copy_from_slice(&(-1e-8f32).to_le_bytes());
    assert_eq!(Track::decode(&edge).unwrap().pose(8).0[0], -1e-8);
    edge[section2 + 5..section2 + 9].copy_from_slice(&(-1f32).to_le_bytes());
    assert!(Track::decode(&edge).is_err());
    let mut bad = compressed(&[0; 16]);
    assert!(unpack(&bad, 17).is_err());
    bad[1..5].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(unpack(&bad, 16).is_err());
    assert!(mapping(10, 9).is_err());
    assert!(mapping(255, 0).is_err());
    assert_eq!(mapping(46, 3).unwrap(), (174, 90.));
    let mut heights = vec![0; 256 * 256 * 4];
    for bad in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
        heights[..4].copy_from_slice(&bad.to_le_bytes());
        assert!(Heightmap::new(&heights, 100.).is_err());
    }
}

#[test]
fn sunk_tyre_import_and_sloped_grounding_match_gr1() {
    let mut bytes = fixture().clone();
    let start = 95
        + u64::from_le_bytes(bytes[15..23].try_into().unwrap()) as usize
        + u64::from_le_bytes(bytes[23..31].try_into().unwrap()) as usize;
    bytes[start + 4] = 44;
    let styles = crate::gr2_objects::source(44).unwrap().styles.len();
    for style in 0..styles as u8 {
        bytes[start + 17] = style;
        let mut track = Track::decode(&bytes).unwrap();
        assert_eq!(track.objects[8].kind, 172);
        assert_eq!(track.objects[8].auxiliary, style);
        // A curved slope distinguishes two-point GR1 grounding from center sampling.
        track.heights = (0..256 * 256)
            .flat_map(|i| {
                let x = (i % 256) as f32 / 255.;
                (x * x * 0.5).to_le_bytes()
            })
            .collect();
        let gr2 = World::construct(
            &track,
            &[participant()],
            0,
            Default::default(),
            0,
            None,
            false,
        )
        .unwrap();
        track.objects[8].kind = 10;
        track.objects[8].auxiliary = 0;
        let gr1 = World::construct(
            &track,
            &[participant()],
            0,
            Default::default(),
            0,
            None,
            false,
        )
        .unwrap();
        assert_eq!(gr2.objects[8].vec(4), gr1.objects[8].vec(4));
        assert_eq!(gr2.objects[8].vec(16), gr1.objects[8].vec(16));
    }
}

#[test]
fn scenery_styles_preserve_the_authored_byte_and_reject_unknown_pairs() {
    for spec in crate::gr2_objects::SPECS {
        for style in 0..spec.styles.len() as u8 {
            assert_eq!(mapping(spec.source, style).unwrap(), (spec.kind(), 90.));
        }
        assert!(mapping(spec.source, spec.styles.len() as u8).is_err());
    }
    let mut bytes = fixture().clone();
    let start = 95
        + u64::from_le_bytes(bytes[15..23].try_into().unwrap()) as usize
        + u64::from_le_bytes(bytes[23..31].try_into().unwrap()) as usize;
    bytes[start + 4] = 80;
    bytes[start + 17] = 7;
    let mut track = Track::decode(&bytes).unwrap();
    track.validate_handling().unwrap();
    assert_eq!(track.objects[8].kind, 208);
    assert_eq!(track.objects[8].auxiliary, 7);
    let pose = track.pose(8);
    track.reverse().unwrap();
    assert_eq!(track.pose(8), pose);
    assert_eq!(track.objects[8].auxiliary, 7);
}

#[test]
fn authored_guidance_survives_decode_and_reverse() {
    let mut bytes = fixture().clone();
    let start = 95
        + (0..5)
            .map(|i| u64::from_le_bytes(bytes[15 + 8 * i..23 + 8 * i].try_into().unwrap()) as usize)
            .sum::<usize>();
    let n = u64::from_le_bytes(bytes[55..63].try_into().unwrap()) as usize;
    let nodes = [
        [20f32, 20., 0., -4., 7.],
        [20., 40., 90., -5., 6.],
        [40., 20., 180., -3., 8.],
    ];
    let mut section = 3u32.to_le_bytes().to_vec();
    section.extend(nodes.into_iter().flatten().flat_map(f32::to_le_bytes));
    let size = section.len() as u64;
    bytes.splice(start..start + n, section);
    bytes[55..63].copy_from_slice(&size.to_le_bytes());
    let mut track = Track::decode(&bytes).unwrap();
    assert_eq!(
        track.gr2.as_ref().unwrap().racing_guidance[1],
        [90., -5., 6.]
    );
    let native = track.gr2.as_ref().unwrap();
    let route =
        crate::physics::gr2_ai::Route::new(&native.racing, &native.racing_guidance).unwrap();
    assert_eq!(route.corridor.sections[0].left, [16., 20.]);
    assert_eq!(route.corridor.sections[0].right, [27., 20.]);
    let east = route
        .corridor
        .sections
        .iter()
        .find(|s| s.center == [20., 40.])
        .unwrap();
    assert!((east.left[1] - 45.).abs() < 1e-5 && (east.right[1] - 34.).abs() < 1e-5);
    track.reverse().unwrap();
    assert_eq!(
        track.gr2.as_ref().unwrap().racing_guidance[0],
        [0., -8., 3.]
    );
    let native = track.gr2.as_ref().unwrap();
    let reversed =
        crate::physics::gr2_ai::Route::new(&native.racing, &native.racing_guidance).unwrap();
    assert_eq!(reversed.corridor.sections[0].left, [32., 20.]);
    assert_eq!(reversed.corridor.sections[0].right, [43., 20.]);
}

#[test]
fn sessions_select_ai_from_track_format_and_preserve_it_on_continuation() {
    use crate::{physics::ai_module::AiModule, session::Session};
    use serde_json::json;
    use std::{fs, path::Path};

    let root = std::env::temp_dir().join(crate::profiles::new_id());
    fs::create_dir(&root).unwrap();
    let assets = Path::new(env!("GAME_ROOT")).join("assets");
    let mut bytes = with_square_racing_line();
    let start = racing_section_start(&bytes);
    let gr2 = root.join("native.TRACK");
    fs::write(&gr2, &bytes).unwrap();
    let gr1 = assets.join("tracks/RR/kaward.trk");
    let roster = root.join("roster.json");
    fs::write(
        &roster,
        serde_json::to_vec(&json!([{
            "car":assets.join("cars/RR/ReverseRally.car"), "car_index":0,
            "controller":"ai", "skill":100, "consistency":5, "aggression":7
        }]))
        .unwrap(),
    )
    .unwrap();
    let settings = root.join("settings.json");
    let config = crate::settings::GameSettings {
        consumables: Default::default(),
        ..Default::default()
    };
    fs::write(&settings, serde_json::to_vec(&config).unwrap()).unwrap();
    let base = json!({
        "roster":roster, "palette":assets.join("palettes/RR/ReverseRally.pal"),
        "settings_file":settings, "no_scenery":true
    });
    for (path, expected, extra) in [
        (&gr1, AiModule::Gr1, json!({})),
        (&gr2, AiModule::Gr2, json!({})),
        (&gr2, AiModule::Gr2, json!({"reverse_track":true})),
        (&gr2, AiModule::Gr2, json!({"hotlap":true})),
        (
            &gr2,
            AiModule::Gr2,
            json!({"qualifying":{"distance":"laps","length":1}}),
        ),
        (&gr1, AiModule::Gr1, json!({})),
    ] {
        let mut options = base.clone();
        options["track"] = json!(path);
        options
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let mut session = Session::new(&options, &root).unwrap();
        assert_eq!(session.metadata.ai_controller, expected);
        assert_eq!(session.metadata.launch_options.ai_module, expected);
        assert_eq!(session.world.gr2_ai.is_some(), expected == AiModule::Gr2);
        assert_eq!(session.metadata.roster[0].consistency, 5);
        assert_eq!(session.metadata.roster[0].aggression, 7);
        if let Some(ai) = &session.world.gr2_ai {
            assert_eq!(ai.drivers[0].consistency.rating, 5);
            assert_eq!(ai.drivers[0].aggression.get(), 7);
        }
        if path == &gr2 && extra == json!({}) {
            session
                .step_native(crate::session::transport::StepRequest {
                    id: 1,
                    tick: 0,
                    generation: 0,
                    controls: &[[[0; 4]; crate::session::observation::MAX_PLAYERS]],
                    race_context: None,
                    recover: &[],
                })
                .unwrap();
            let mut checkpoint = session.checkpoint().unwrap();
            let restored = Session::from_checkpoint(checkpoint.clone(), &json!({})).unwrap();
            crate::assert_same_fields!(restored.world, session.world);
            checkpoint.metadata.launch_options.ai_module = AiModule::Gr1;
            assert!(
                Session::from_checkpoint(checkpoint, &json!({}))
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("Saved AI module differs from the track format")
            );
        }
        options["ai_module"] = json!("gr1");
        assert!(
            Session::new(&options, &root)
                .err()
                .unwrap()
                .to_string()
                .contains("Unknown session option `ai_module`")
        );
    }
    // A valid course with no room for the GR2 car must fail admission.
    for i in 0..4 {
        let offset = start + 4 + i * 20;
        bytes[offset + 12..offset + 16].copy_from_slice(&(-0.1f32).to_le_bytes());
        bytes[offset + 16..offset + 20].copy_from_slice(&0.1f32.to_le_bytes());
    }
    fs::write(&gr2, bytes).unwrap();
    let mut options = base;
    options["track"] = json!(gr2);
    let error = Session::new(&options, &root).err().unwrap();
    assert!(error.to_string().contains("too narrow"), "{error:#}");
    // Human driving does not depend on an AI corridor or AI pit strategy.
    fs::write(
        &roster,
        serde_json::to_vec(&json!([{
            "car":assets.join("cars/RR/ReverseRally.car"), "car_index":0, "controller":"human"
        }]))
        .unwrap(),
    )
    .unwrap();
    let mut config = config;
    config.consumables.fuel_use = 100;
    config.consumables.damage = 100;
    fs::write(&settings, serde_json::to_vec(&config).unwrap()).unwrap();
    let human = Session::new(&options, &root).unwrap();
    assert!(human.world.gr2_ai.is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn track_defaults_resolve_for_fresh_sessions_and_checkpoint_keeps_captured_conditions() {
    use crate::{
        lighting::StartTime,
        session::Session,
        settings::{self, GameSettings},
        track_editor::{Defaults, Document},
        weather::{Atmosphere, Preset, Weather},
    };
    use serde_json::json;
    let root = std::env::temp_dir().join(crate::profiles::new_id());
    std::fs::create_dir(&root).unwrap();
    let assets = std::path::Path::new(env!("GAME_ROOT")).join("assets");
    let mut document =
        Document::decode(include_bytes!("../../../assets/tracks/RR/Aragon.track")).unwrap();
    document
        .set_defaults(Defaults {
            use_gr1_objects: false,
            default_time_of_day: Some(StartTime::from_minutes(1127).unwrap()),
            default_weather: Some(Atmosphere::Foggy),
            rain_probability: Some(crate::assets::gr2::conditions::RainProbability::High),
        })
        .unwrap();
    let track = root.join("defaults.track");
    std::fs::write(&track, document.encode().unwrap()).unwrap();
    let roster = root.join("roster.json");
    std::fs::write(
        &roster,
        serde_json::to_vec(&json!([{
            "car":assets.join("cars/RR/ReverseRally.car"), "car_index":0, "controller":"human"
        }]))
        .unwrap(),
    )
    .unwrap();
    let mut config = GameSettings::default();
    config.game.lighting.start_time = StartTime::MORNING.into();
    let settings_path = root.join("settings.json");
    std::fs::write(&settings_path, serde_json::to_vec(&config).unwrap()).unwrap();
    let options = json!({"roster":roster,"track":track,"settings_file":settings_path,"no_scenery":true,"palette":assets.join("palettes/RR/ReverseRally.pal")});
    let expected_weather = Weather {
        atmosphere: Some(Atmosphere::Foggy),
        ..config.game.weather.resolve(0)
    };
    let mut captured = None;
    for extra in [
        json!({}),
        json!({"reverse_track":true}),
        json!({"hotlap":true}),
        json!({"qualifying":{"distance":"laps","length":1}}),
    ] {
        let mut launch = options.clone();
        launch
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let session = Session::new(&launch, &root).unwrap();
        assert_eq!(session.metadata.lighting.start_time.minutes(), 1127);
        assert_eq!(session.world.weather, expected_weather);
        assert_eq!(session.world.wetness, 0.);
        assert_eq!(session.metadata.weather, expected_weather);
        if extra == json!({}) {
            captured = Some((session.checkpoint().unwrap(), session.world.fields()));
        }
    }
    config.game.use_track_time = false;
    config.game.weather.set_preset(Preset::HeavyRain);
    settings::save(&settings_path, &config).unwrap();
    let overridden = Session::new(&options, &root).unwrap();
    assert_eq!(overridden.metadata.lighting.start_time.minutes(), 480);
    assert_eq!(overridden.world.weather, config.game.weather.resolve(0));
    assert_eq!(overridden.world.wetness, 0.8);
    config.game.use_track_time = true;
    config.game.use_track_weather = true;
    config.game.weather.mode = crate::weather::Mode::Random;
    settings::save(&settings_path, &config).unwrap();
    let randomized = Session::new(&options, &root).unwrap();
    assert_eq!(randomized.world.weather.mode, crate::weather::Mode::Random);
    assert_eq!(randomized.world.weather.rain_chance, 60);
    // The track's Foggy default sky does not fix a Random start.
    assert_eq!(randomized.world.weather.atmosphere, None);
    let random_checkpoint = randomized.checkpoint().unwrap();
    document.set_defaults(Defaults::default()).unwrap();
    std::fs::write(&track, document.encode().unwrap()).unwrap();
    config.game.weather.set_preset(Preset::Foggy);
    settings::save(&settings_path, &config).unwrap();
    let without_defaults = Session::new(&options, &root).unwrap();
    assert_eq!(without_defaults.metadata.lighting.start_time.minutes(), 720);
    assert_eq!(without_defaults.world.weather.atmosphere, None);
    assert_eq!(
        without_defaults.world.weather.rain_chance,
        config.game.weather.rain_chance
    );
    let (checkpoint, fields) = captured.unwrap();
    let resumed = Session::from_checkpoint(checkpoint, &json!({})).unwrap();
    assert_eq!(resumed.metadata.lighting.start_time.minutes(), 1127);
    assert_eq!(resumed.world.weather, expected_weather);
    assert_eq!(resumed.world.fields(), fields);
    let restored_random = Session::from_checkpoint(random_checkpoint, &json!({})).unwrap();
    crate::assert_same_fields!(restored_random.world, randomized.world);
    assert_eq!(restored_random.metadata.lighting.start_time.minutes(), 1127);
    assert_eq!(restored_random.metadata.weather.rain_chance, 60);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn gr2_module_roundtrips_full_world_and_decisions() {
    gr2_world_roundtrip(false, false);
}

#[test]
fn global_ai_overrides_cover_all_24_gr2_drivers_without_editing_profiles() {
    use crate::{session::Session, settings};
    use serde_json::json;
    use std::{fs, path::Path};
    let root = std::env::temp_dir().join(crate::profiles::new_id());
    fs::create_dir(&root).unwrap();
    let assets = Path::new(env!("GAME_ROOT")).join("assets");
    let roster: Vec<_> = (0..24)
        .map(|i| {
            json!({
                "car":assets.join("cars/RR/ReverseRally.car"), "car_index":1,
                "controller":"ai", "skill":60 + i, "pace": i % 10 + 1, "consistency":i % 11,
                "aggression":i % 10 + 1,
            })
        })
        .collect();
    let bytes = serde_json::to_vec(&roster).unwrap();
    fs::write(root.join("roster.json"), &bytes).unwrap();
    // A small synthetic course keeps route preparation cheap; only the
    // override resolution for every slot matters here.
    fs::write(root.join("native.track"), with_square_racing_line()).unwrap();
    let options = json!({
        "roster":root.join("roster.json"), "track":root.join("native.track"),
        "palette":assets.join("palettes/RR/ReverseRally.pal"), "settings_file":root.join("settings.json"),
        "no_scenery":true,
    });
    let mut config = settings::GameSettings {
        consumables: Default::default(),
        ..Default::default()
    };
    config.game.extended_starting_grid = true;
    config.game.ai_dynamic_baseline = 170;
    config.game.ai_dynamic_range = crate::ai_skills::Range::None;
    config.game.ai_consistency_override = Some(2);
    config.game.ai_aggression_override = Some(9);
    fs::write(
        root.join("settings.json"),
        serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    let overridden = Session::new(&options, &root).unwrap();
    assert_eq!(overridden.world.skills, vec![Some(170); 24]);
    for (slot, driver) in overridden
        .world
        .gr2_ai
        .as_ref()
        .unwrap()
        .drivers
        .iter()
        .enumerate()
    {
        assert_eq!(driver.consistency.rating, 2);
        assert_eq!(driver.aggression.get(), 9);
        assert_eq!(overridden.metadata.roster[slot].skill, Some(170));
        assert_eq!(overridden.metadata.roster[slot].consistency, 2);
        assert_eq!(overridden.metadata.roster[slot].aggression, 9);
    }
    assert_eq!(fs::read(root.join("roster.json")).unwrap(), bytes);
    for (skill, consistency) in [(None, Some(0)), (Some(0), None)] {
        config.game.ai_skill_mode = if skill.is_some() {
            crate::ai_skills::Mode::Dynamic
        } else {
            crate::ai_skills::Mode::Fixed
        };
        config.game.ai_dynamic_baseline = skill.unwrap_or(100);
        config.game.ai_consistency_override = consistency;
        config.game.ai_aggression_override = skill.map(|_| 1);
        settings::save(&root.join("settings.json"), &config).unwrap();
        let session = Session::new(&options, &root).unwrap();
        for slot in 0..24 {
            assert_eq!(
                session.world.skills[slot],
                Some(skill.unwrap_or(60 + slot as u8))
            );
            assert_eq!(
                session.world.gr2_ai.as_ref().unwrap().drivers[slot]
                    .consistency
                    .rating,
                consistency.unwrap_or(slot as u8 % 11)
            );
            assert_eq!(
                session.world.gr2_ai.as_ref().unwrap().drivers[slot]
                    .aggression
                    .get(),
                skill.map_or(slot as u8 % 10 + 1, |_| 1)
            );
        }
    }
    let resumed = Session::from_checkpoint(overridden.checkpoint().unwrap(), &json!({})).unwrap();
    crate::assert_same_fields!(resumed.world, overridden.world);
    config.game.ai_skill_mode = crate::ai_skills::Mode::Dynamic;
    config.game.ai_dynamic_baseline = 80;
    config.game.ai_dynamic_baseline_mode = crate::ai_skills::BaselineMode::Manual;
    config.game.ai_dynamic_range = crate::ai_skills::Range::High;
    settings::save(&root.join("settings.json"), &config).unwrap();
    let drivers: Vec<_> = (0..24)
        .map(|i| crate::session::Driver {
            controller: crate::session::metadata::Controller::Ai,
            skill: Some(60 + i),
            pace: i % 10 + 1,
            ..Default::default()
        })
        .collect();
    let assignment = crate::ai_skills::Assignment::new(&drivers, &config.game, 93).unwrap();
    let mut seeded = options.clone();
    seeded["ai_skill_assignment"] = json!(assignment);
    let dynamic = Session::new(&seeded, &root).unwrap();
    assert_eq!(dynamic.world.rng.cursor, overridden.world.rng.cursor);
    let levels = crate::ai_skills::curve(80, crate::ai_skills::Range::High, 93).unwrap();
    for slot in 0..24 {
        assert_eq!(dynamic.world.skills[slot], Some(levels[slot % 10]));
        assert_eq!(
            dynamic.metadata.roster[slot].profile_skill,
            Some(60 + slot as u8)
        );
    }
    let continued = Session::from_checkpoint(dynamic.checkpoint().unwrap(), &json!({})).unwrap();
    crate::assert_same_fields!(continued.world, dynamic.world);
    assert_eq!(continued.metadata.ai_skill_assignment, assignment);
    let mut human_roster = roster;
    human_roster[0]["controller"] = json!("human");
    human_roster[0].as_object_mut().unwrap().remove("skill");
    fs::write(
        root.join("roster.json"),
        serde_json::to_vec(&human_roster).unwrap(),
    )
    .unwrap();
    config.game.ai_consistency_override = Some(0);
    settings::save(&root.join("settings.json"), &config).unwrap();
    let mixed = Session::new(&options, &root).unwrap();
    assert_eq!(mixed.world.skills[0], None);
    assert_eq!(
        mixed.world.gr2_ai.as_ref().unwrap().drivers[0]
            .consistency
            .rating,
        10
    );
    assert_eq!(
        fs::read(root.join("roster.json")).unwrap(),
        serde_json::to_vec(&human_roster).unwrap()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn gr2_reverse_wet_world_restores_ai_local_water_forecasts_and_rewind_together() {
    gr2_world_roundtrip(true, true);
}

/// Dry forward and wet reverse runs cover both conditions in both directions.
fn gr2_world_roundtrip(wet: bool, reverse: bool) {
    use crate::physics::{
        ai_module::{self, AiModule},
        step,
    };
    let mut track = Track::decode(fixture()).unwrap();
    let g = track.gr2.as_mut().unwrap();
    g.racing = vec![[100., 100.], [100., 130.], [130., 130.], [130., 100.]];
    g.racing_guidance = vec![
        [315., -4., 6.],
        [45., -4., 6.],
        [135., -4., 6.],
        [225., -4., 6.],
    ];
    if reverse {
        track.reverse().unwrap();
    }
    let mut p = participant();
    p.skill = Some(100);
    let mut world = World::construct(&track, &[p], 0, Default::default(), 0, None, false).unwrap();
    if wet {
        world.weather.rain = crate::weather::Rain::Moderate;
        world.wetness = 0.8;
        let point = world.cars[0].state.vec(0x58);
        for _ in 0..200 {
            world
                .local_water
                .dry(0, point, 1., 20., world.wetness, world.ids.len());
        }
        assert!(world.local_water.cells.iter().any(|v| *v != 0));
    }
    let legacy = world.clone();
    ai_module::select(&mut world, &track, AiModule::Gr1).unwrap();
    crate::physics::gr2_ai::consistency::configure(&mut world, &[0], 19).unwrap();
    crate::assert_same_fields!(world, legacy);
    // Consumables no longer require pits: this pitless track still admits GR2
    // AI, which plans no service routes.
    let mut pitless = world.clone();
    pitless.settings.fuel_use = 1;
    ai_module::select(&mut pitless, &track, AiModule::Gr2).unwrap();
    assert!(pitless.gr2_ai.as_ref().unwrap().pits.is_empty());
    ai_module::select(&mut world, &track, AiModule::Gr2).unwrap();
    let perfect = world.clone();
    crate::physics::gr2_ai::consistency::configure(&mut world, &[10], 19).unwrap();
    crate::assert_same_fields!(world, perfect);
    crate::physics::gr2_ai::consistency::configure(&mut world, &[5], 19).unwrap();
    let template = world.clone();
    let driver = &mut world.gr2_ai.as_mut().unwrap().drivers[0];
    // Capture an error in progress, rather than only testing idle timers.
    let mut consistency = serde_json::to_value(&driver.consistency).unwrap();
    consistency["mistake"] = serde_json::json!("LateTurnIn");
    consistency["until"] = serde_json::json!(40);
    consistency["next_allowed"] = serde_json::json!(1_200);
    consistency["severity"] = serde_json::json!(0.12);
    driver.consistency = serde_json::from_value(consistency).unwrap();
    driver.initialized = true;
    driver.progress = 5.;
    driver.boundary_active = true;
    let restored = persistence::restore_binary(&template, world.fields()).unwrap();
    crate::assert_same_fields!(restored, world);
    let mut recorded = world.clone();
    let mut regenerated = world.clone();
    for _ in 0..5 {
        let e = step::advance_observed(&mut world, &[[false; 4]], None).unwrap();
        step::advance_observed(&mut recorded, &[[false; 4]], Some(&e.decisions)).unwrap();
        step::advance(&mut regenerated, &[[false; 4]]).unwrap();
    }
    crate::assert_same_fields!(world, recorded);
    crate::assert_same_fields!(world, regenerated);
    let schema = crate::recording::Schema::new(&world);
    let image = schema.capture(&world, &serde_json::json!({})).unwrap();
    let parsed = crate::recording::Schema::parse(&schema.value()).unwrap();
    assert_eq!(
        parsed.capture(&world, &serde_json::json!({})).unwrap(),
        image
    );
    let mut reordered = schema.value();
    reordered["fields"].as_array_mut().unwrap().reverse();
    let reordered = crate::recording::Schema::parse(&reordered).unwrap();
    let reordered_image = reordered.capture(&world, &serde_json::json!({})).unwrap();
    assert_eq!(
        reordered.decode(&reordered_image).unwrap(),
        schema.decode(&image).unwrap()
    );
    let mut duplicate = schema.value();
    let first = duplicate["fields"][0].clone();
    duplicate["fields"].as_array_mut().unwrap().push(first);
    assert!(crate::recording::Schema::parse(&duplicate).is_err());
    // Recovery phase changes must retain only small patches and preserve terrain.
    let mut growing = world.clone();
    let mut compact = crate::recording::rewind::History::new(
        crate::recording::rewind::Config::seconds(1),
        world.tick,
        image.clone(),
    )
    .unwrap();
    for (phase, attempt) in [
        ("Forward", 0),
        ("Reverse", 1),
        ("Forward", 5),
        ("Racing", 0),
    ] {
        growing.tick += 1;
        let state = &mut growing.gr2_ai.as_mut().unwrap().drivers[0].rejoin;
        let mut value = serde_json::to_value(&*state).unwrap();
        value["phase"] = serde_json::json!(phase);
        value["attempt"] = serde_json::json!(attempt);
        value["until"] = serde_json::json!(growing.tick + 120);
        *state = serde_json::from_value(value).unwrap();
        crate::assert_same_fields!(
            persistence::restore_binary(&template, growing.fields()).unwrap(),
            growing
        );
        let before = compact.memory().patch_bytes;
        compact
            .push_world(growing.tick, &schema, &growing, &serde_json::json!({}))
            .unwrap();
        assert!(
            compact.memory().patch_bytes - before < 64 * 1024,
            "An AI recovery phase change should retain only a small state patch"
        );
        assert_eq!(
            compact.image(),
            schema.capture(&growing, &serde_json::json!({})).unwrap()
        );
    }
    compact.seek(world.tick).unwrap();
    assert_eq!(compact.image(), image);
    let restored = schema.restore_world(&template, &image, false).unwrap().0;
    crate::assert_same_fields!(world, restored);
    let before = world.clone();
    let tick = world.tick;
    let mut history = crate::recording::rewind::History::new(
        crate::recording::rewind::Config::seconds(1),
        tick,
        image,
    )
    .unwrap();
    step::advance(&mut world, &[[false; 4]]).unwrap();
    history
        .push_world(world.tick, &schema, &world, &serde_json::json!({}))
        .unwrap();
    assert_eq!(
        history.image(),
        schema.capture(&world, &serde_json::json!({})).unwrap()
    );
    history.seek(tick).unwrap();
    let mut rewound = schema
        .restore_world(&template, history.image(), false)
        .unwrap()
        .0;
    crate::assert_same_fields!(rewound, before);
    step::advance(&mut rewound, &[[false; 4]]).unwrap();
    crate::assert_same_fields!(rewound, world);
    history.seek(world.tick).unwrap();
    crate::assert_same_fields!(
        schema
            .restore_world(&template, history.image(), false)
            .unwrap()
            .0,
        world
    );
    let mut wrong_corridor = world.clone();
    wrong_corridor
        .gr2_ai
        .as_mut()
        .unwrap()
        .route
        .corridor
        .sections[0]
        .left[0] += 1.;
    assert!(persistence::restore_binary(&template, wrong_corridor.fields()).is_err());
    let old_image = history.image().to_vec();
    assert!(
        history
            .push_world(
                world.tick + 1,
                &schema,
                &wrong_corridor,
                &serde_json::json!({})
            )
            .is_err()
    );
    assert_eq!(history.image(), old_image);
    assert_eq!(history.tick(), world.tick);
    assert!(
        schema
            .capture(&wrong_corridor, &serde_json::Value::Null)
            .is_err()
    );

    // Independent but identical routes still pass the full identity fallback.
    let mut detached = world.clone();
    let route = &mut detached.gr2_ai.as_mut().unwrap().route;
    *route = (**route).clone().into();
    assert_eq!(
        schema.capture(&detached, &serde_json::json!({})).unwrap(),
        old_image
    );

    // Dirty byte/word pages, growing/shrinking race metadata, seeks, and a new
    // branch must all produce exactly the canonical full-capture image.
    let mut images = vec![old_image];
    let first_tick = world.tick;
    let mut retained_buffer = None;
    for index in 0..4 {
        world.tick += 1;
        world.drawing.depth[index * 4096] ^= 0x1234;
        world.drawing.base[index * 4096] ^= 1;
        world.drawing.pixels[index * 4096] ^= 2;
        world.material[index * 4096] ^= 3;
        world.local_water.cells[index * 4096] ^= 4;
        let race =
            serde_json::json!({"varying": "x".repeat(if index % 2 == 0 { 10000 } else { 1 })});
        history
            .push_world(world.tick, &schema, &world, &race)
            .unwrap();
        images.push(schema.capture(&world, &race).unwrap());
        assert_eq!(history.image(), images.last().unwrap());
        let buffer = (history.image().as_ptr(), history.memory().image_bytes);
        if let Some(retained) = retained_buffer {
            assert_eq!(
                buffer, retained,
                "Small tail changes reuse the terrain image"
            );
        }
        retained_buffer = Some(buffer);
        assert!(history.memory().total_bytes() <= history.config.max_bytes);
    }
    for index in [0, 4, 1, 3, 2] {
        history.seek(first_tick + index as u64).unwrap();
        assert_eq!(history.image(), images[index]);
    }
    history.branch();
    world.tick = first_tick + 3;
    history
        .push_world(first_tick + 3, &schema, &world, &serde_json::Value::Null)
        .unwrap();
    assert_eq!(
        history.image(),
        schema.capture(&world, &serde_json::Value::Null).unwrap()
    );
    let image = history.image().to_vec();
    let max_bytes = image.len() + 64 * 1024;
    let mut bounded = crate::recording::rewind::History::new(
        crate::recording::rewind::Config {
            ticks: 3,
            max_bytes,
        },
        world.tick,
        image,
    )
    .unwrap();
    for _ in 0..2 {
        world.tick += 1;
        world.material[4096] ^= 1;
        bounded
            .push_world(world.tick, &schema, &world, &serde_json::Value::Null)
            .unwrap();
        assert_eq!(
            bounded.image(),
            schema.capture(&world, &serde_json::Value::Null).unwrap()
        );
        assert_eq!(bounded.memory().cache_bytes, 0);
        assert!(bounded.memory().total_bytes() <= max_bytes);
    }
    let mut corrupt = world.clone();
    corrupt.gr2_ai.as_mut().unwrap().drivers[0].progress = f32::NAN;
    assert!(persistence::restore_binary(&template, corrupt.fields()).is_err());
    assert!(ai_module::select(&mut world, &track, AiModule::Gr1).is_err());
    if !reverse {
        track.reverse().unwrap();
    }
    let g = track.gr2.unwrap();
    assert_eq!(g.racing_guidance[0], [45., -6., 4.]);
}

#[test]
fn gr2_pit_service_restores_consumables_and_roundtrips_every_phase() {
    use crate::physics::{
        ai_module::{self, AiModule},
        gr2_ai::pit::Phase,
        math::*,
        step,
        world::Settings,
    };
    let mut track = Track::decode(&with_pit_crews(1)).unwrap();
    let g = track.gr2.as_mut().unwrap();
    g.racing = vec![[100., 100.], [100., 180.], [160., 180.], [160., 100.]];
    g.racing_guidance = vec![
        [0., -12., 12.],
        [90., -12., 12.],
        [180., -12., 12.],
        [270., -12., 12.],
    ];
    g.pit_line = vec![[100., 110.], [110., 130.], [110., 150.], [100., 170.]];
    g.pit_guidance = vec![[0., -10., 10.]; 4];
    g.pits[0] = [110., 140., -std::f32::consts::FRAC_PI_2];
    // Reversed service with restores at every phase is covered on real tracks
    // by gr2_ai::pit_tests::endpoint_service_restores_complete_worlds_in_both_directions.
    let mut p = participant();
    p.skill = Some(100);
    p.car =
        crate::assets::car::decode_pack(include_bytes!("../../../assets/cars/RR/ReverseRally.car"))
            .unwrap()
            .remove(0);
    let mut world = World::construct(
        &track,
        &[p],
        0,
        Settings {
            fuel_use: 20,
            tyre_wear: 100,
            damage: 100,
            ..Default::default()
        },
        0,
        Some(20),
        false,
    )
    .unwrap();
    ai_module::select(&mut world, &track, AiModule::Gr2).unwrap();
    let entry = world.gr2_ai.as_ref().unwrap().pits[0].entry;
    let schema = crate::recording::Schema::new(&world);
    schema.capture(&world, &serde_json::Value::Null).unwrap();
    let mut wrong_pit = world.clone();
    wrong_pit.gr2_ai.as_mut().unwrap().pits[0].entry += 1.;
    assert!(
        schema
            .capture(&wrong_pit, &serde_json::Value::Null)
            .is_err()
    );
    let car = &mut world.cars[0];
    let entry_point = track.gr2.as_ref().unwrap().pit_line[0];
    let y = world
        .heightmap
        .height([entry_point[0], 0., entry_point[1]], true)
        + car.param(0x14);
    let position = [entry_point[0], y, entry_point[1]];
    car.state.set_vec(0x58, position);
    car.state.set_vec(0x64, [0.; 3]);
    car.state.set_vec(0x70, [0.; 3]);
    car.state.set_vec(0x7c, [1., 0., 0.]);
    car.state.set_vec(0x88, [0., 1., 0.]);
    car.state.set_vec(0x94, [0., 0., 1.]);
    for i in 0..4 {
        let mut point = add(position, car.wheel(i));
        point[1] = world.heightmap.height(point, false);
        car.set_point(i, point);
    }
    car.state.set_u16(0xe0, 10000);
    car.state.set_u16(0xde, 10000);
    car.state.set_u16(0xe2, 10000);
    let d = &mut world.gr2_ai.as_mut().unwrap().drivers[0];
    d.initialized = true;
    d.progress = entry;
    let template = world.clone();
    let mut phases = std::collections::BTreeSet::new();
    for _ in 0..6000 {
        let phase = world.gr2_ai.as_ref().unwrap().drivers[0].pit.phase;
        if phases.insert(format!("{phase:?}")) {
            if phase == Phase::Service {
                let mut interrupted = world.clone();
                let crew = interrupted.gr2_ai.as_ref().unwrap().drivers[0]
                    .pit
                    .crew
                    .unwrap();
                interrupted.pits[crew].raw[0] = 6;
                let mut car = interrupted.cars[0].clone();
                crate::physics::gr2_ai::decide(&mut car, 0, &mut interrupted).unwrap();
                assert_eq!(
                    interrupted.gr2_ai.as_ref().unwrap().drivers[0].pit.phase,
                    Phase::Approach
                );
                assert_eq!(interrupted.gr2_ai.as_ref().unwrap().drivers[0].pit.stops, 0);
            }
            let mut restored = persistence::restore_binary(&template, world.fields()).unwrap();
            let mut expected = world.clone();
            for _ in 0..5 {
                let events = step::advance_observed(&mut expected, &[[false; 4]], None).unwrap();
                step::advance_observed(&mut restored, &[[false; 4]], Some(&events.decisions))
                    .unwrap();
                crate::assert_same_fields!(expected, restored);
            }
        }
        step::advance(&mut world, &[[false; 4]]).unwrap();
        let d = &world.gr2_ai.as_ref().unwrap().drivers[0];
        if d.pit.phase == Phase::Racing && d.pit.stops > 0 {
            break;
        }
    }
    let d = &world.gr2_ai.as_ref().unwrap().drivers[0];
    assert_eq!(d.pit.stops, 1, "{:?}", d.pit);
    assert_eq!(d.pit.phase, Phase::Racing);
    assert!(phases.contains("Service") && phases.contains("Exit") && phases.contains("Rejoin"));
    assert!(world.cars[0].state.u16(0xe0) > 50000);
    assert!(world.cars[0].state.u16(0xde) > 50000);
    assert_eq!(world.cars[0].state.u16(0xe2), 0);
    let mut invalid = world.clone();
    invalid.gr2_ai.as_mut().unwrap().drivers[0].pit.crew = Some(999);
    assert!(persistence::restore_binary(&template, invalid.fields()).is_err());
    invalid = world.clone();
    invalid.gr2_ai.as_mut().unwrap().drivers[0].pit.progress = f32::NAN;
    assert!(persistence::restore_binary(&template, invalid.fields()).is_err());
    invalid = world.clone();
    invalid.gr2_ai.as_mut().unwrap().drivers[0].pit.segment = usize::MAX;
    assert!(persistence::restore_binary(&template, invalid.fields()).is_err());
    // A real occupied-crew wait must reset the recovery timer. Once the crew
    // is free, a car that still fails to move is an ordinary recoverable stall.
    let mut human = participant();
    human.id = "Jukka da Kre".into();
    let mut ai = participant();
    ai.skill = Some(100);
    let mut queue = World::construct(
        &track,
        &[ai, human],
        0,
        Settings {
            fuel_use: 20,
            ..Default::default()
        },
        0,
        Some(20),
        false,
    )
    .unwrap();
    ai_module::select(&mut queue, &track, AiModule::Gr2).unwrap();
    let center = queue.pits[0].vec(0x16c);
    queue.cars[0]
        .state
        .set_vec(0x58, [center[0], center[1], center[2] - 6.]);
    queue.cars[1].state.set_vec(0x58, center);
    queue.cars[0].state.raw[1] = 3;
    crate::physics::pits::assign(&mut queue.pits[0], 1);
    let d = &mut queue.gr2_ai.as_mut().unwrap().drivers[0];
    d.pit.phase = Phase::Approach;
    d.pit.crew = Some(0);
    d.target_speed = 0.;
    assert!(crate::physics::recovery::stalled_ai(&mut queue).is_empty());
    queue.tick += 400;
    assert!(crate::physics::recovery::stalled_ai(&mut queue).is_empty());
    queue.pits[0].raw[0] = 6;
    assert!(crate::physics::recovery::stalled_ai(&mut queue).is_empty());
    queue.tick += 300;
    assert_eq!(crate::physics::recovery::stalled_ai(&mut queue), [0]);
    let mut malformed = track.clone();
    malformed.gr2.as_mut().unwrap().pit_guidance.clear();
    assert!(
        crate::physics::gr2_ai::Context::new(&malformed, &template)
            .unwrap_err()
            .to_string()
            .contains("pit route")
    );
}

#[test]
fn gr2_module_clearance_moves_reference_away_from_solid_scenery() {
    use crate::physics::{gr2_ai, records::ObjectRecord};
    let mut track = Track::decode(fixture()).unwrap();
    let g = track.gr2.as_mut().unwrap();
    g.racing = vec![[100., 100.], [100., 130.], [130., 130.], [130., 100.]];
    g.racing_guidance = vec![
        [315., -5., 5.],
        [45., -5., 5.],
        [135., -5., 5.],
        [225., -5., 5.],
    ];
    let mut world = World::construct(
        &track,
        &[participant()],
        0,
        Default::default(),
        0,
        None,
        false,
    )
    .unwrap();
    world.objects = vec![ObjectRecord::default(); 7].into();
    let original = gr2_ai::Context::new(&track, &world).unwrap();
    let y = world.heightmap.height([100., 0., 100.], true);
    world.objects[6].raw[0] = 9;
    world.objects[6].set_vec(4, [100., y, 100.]);
    let adjusted = gr2_ai::Context::new(&track, &world).unwrap();
    let a = original.route.samples[0].position;
    let b = adjusted.route.samples[0].position;
    assert!((a[0] - b[0]).hypot(a[1] - b[1]) > 2.);
    assert!(
        adjusted
            .route
            .samples
            .iter()
            .all(|s| s.left < 0. && s.right > 0. && s.curvature.is_finite())
    );
    assert!(
        adjusted
            .route
            .samples
            .windows(2)
            .all(|s| s[1].distance > s[0].distance)
    );
    assert!(
        adjusted
            .route
            .limits
            .iter()
            .all(|v| v.is_finite() && *v > 0.)
    );
}

#[test]
fn gr2_traffic_mixed_roster_restores_each_route_and_passing_decision() {
    use crate::physics::{
        ai_module::{self, AiModule},
        step,
    };
    let mut track = Track::decode(fixture()).unwrap();
    let g = track.gr2.as_mut().unwrap();
    g.racing = vec![[100., 100.], [100., 130.], [130., 130.], [130., 100.]];
    g.racing_guidance = vec![
        [315., -6., 6.],
        [45., -6., 6.],
        [135., -6., 6.],
        [225., -6., 6.],
    ];
    let mut a = participant();
    a.skill = Some(100);
    let mut b = a.clone();
    b.skill = Some(0);
    b.id = "Jukka da Kre".into();
    b.car.definition.set(0x10, 1.4);
    b.car.definition.set(0xa4, b.car.definition.get(0xa4) * 0.8);
    let mut world =
        World::construct(&track, &[a, b], 0, Default::default(), 0, None, false).unwrap();
    ai_module::select(&mut world, &track, AiModule::Gr2).unwrap();
    let ai = world.gr2_ai.as_ref().unwrap();
    assert_ne!(ai.route_for(0).bytes(), ai.route_for(1).bytes());
    let template = world.clone();
    for (i, d) in world
        .gr2_ai
        .as_mut()
        .unwrap()
        .drivers
        .iter_mut()
        .enumerate()
    {
        d.traffic_offset = if i == 0 { -1. } else { 1. };
        d.traffic_active = true;
        d.traffic_lane = if i == 0 { -3.25 } else { 3.25 };
    }
    let saved = world.fields();
    let mut replay = persistence::restore_binary(&template, saved.clone()).unwrap();
    assert_eq!(saved, replay.fields());
    let original = world.fields();
    for _ in 0..8 {
        let events = step::advance_observed(&mut world, &[[false; 4]; 2], None).unwrap();
        step::advance_observed(&mut replay, &[[false; 4]; 2], Some(&events.decisions)).unwrap();
        crate::assert_same_fields!(world, replay);
    }
    assert_ne!(original, world.fields());
    let schema = crate::recording::Schema::new(&world);
    let image = schema.capture(&world, &serde_json::json!({})).unwrap();
    let restored = schema.restore_world(&template, &image, false).unwrap().0;
    crate::assert_same_fields!(world, restored);
    let mut altered = template.clone();
    altered.gr2_ai.as_mut().unwrap().other_routes[0].limits[0] += 1.;
    assert!(schema.capture(&altered, &serde_json::Value::Null).is_err());
    assert!(persistence::restore_binary(&altered, world.fields()).is_err());
}

#[test]
fn gr2_traffic_keeps_progress_when_the_road_is_blocked() {
    use crate::physics::{
        ai_module::{self, AiModule},
        math::*,
        step,
    };
    let mut track = Track::decode(fixture()).unwrap();
    let g = track.gr2.as_mut().unwrap();
    g.racing = vec![[100., 100.], [100., 180.], [140., 180.], [140., 100.]];
    g.racing_guidance = vec![
        [0., -2.5, 2.5],
        [90., -2.5, 2.5],
        [180., -2.5, 2.5],
        [270., -2.5, 2.5],
    ];
    let mut ai = participant();
    ai.skill = Some(100);
    let mut human = participant();
    human.id = "Jukka da Kre".into();
    let mut world =
        World::construct(&track, &[ai, human], 0, Default::default(), 0, None, false).unwrap();
    ai_module::select(&mut world, &track, AiModule::Gr2).unwrap();
    for (slot, distance) in [(0, 0.), (1, 12.)] {
        let s = world
            .gr2_ai
            .as_ref()
            .unwrap()
            .route
            .sample(distance)
            .clone();
        let (position, up) = world
            .heightmap
            .query([s.position[0], 0., s.position[1]])
            .unwrap();
        let right = cross(up, [s.tangent[0], 0., s.tangent[1]]);
        let right = divide(right, sqrt(xyz(right, right)) + 0.001);
        let forward = cross(right, up);
        let car = &mut world.cars[slot];
        let position = add(position, scale(up, car.param(0x14)));
        car.state.set_vec(0x58, position);
        car.state.set_vec(0x7c, right);
        car.state.set_vec(0x88, up);
        car.state.set_vec(0x94, forward);
        for wheel in 0..4 {
            let local = car.wheel(wheel);
            let mut p = add(
                add(add(position, scale(right, local[0])), scale(up, local[1])),
                scale(forward, local[2]),
            );
            p[1] = world.heightmap.height(p, false);
            car.set_point(wheel, p);
        }
    }
    let mut stopped = 0;
    let mut worst_stopped = 0;
    let mut noticed = false;
    for tick in 0..600 {
        step::advance_observed(&mut world, &[[false; 4]; 2], None).unwrap();
        let d = &world.gr2_ai.as_ref().unwrap().drivers[0];
        noticed |= d.traffic_target == Some(1);
        assert!(d.target_speed + 0.001 >= d.free_speed * 0.92);
        let velocity = world.cars[0].state.vec(0x64);
        if tick >= 50 {
            stopped = if velocity[0].hypot(velocity[2]) < 0.5 {
                stopped + 1
            } else {
                0
            };
            worst_stopped = worst_stopped.max(stopped);
        }
    }
    assert!(
        noticed,
        "The obstruction must participate in traffic planning"
    );
    assert!(
        worst_stopped < 50,
        "A traffic standstill fails the AI test: {worst_stopped} ticks"
    );
    assert!(
        world.gr2_ai.as_ref().unwrap().drivers[0].progress > 20.,
        "Make progress without waiting for the human to drive away"
    );
}

#[test]
fn gr2_clear_road_controls_and_physics_do_not_depend_on_roster_size() {
    use crate::physics::{
        ai_module::{self, AiModule},
        step,
    };
    let track = Track::decode(include_bytes!("../../../assets/tracks/RR/Sokol.track")).unwrap();
    let car =
        crate::assets::car::decode_pack(include_bytes!("../../../assets/cars/RR/ReverseRally.car"))
            .unwrap()
            .remove(1);
    let roster: Vec<_> = crate::physics::world::IDS[..4]
        .iter()
        .map(|id| Participant {
            id: (*id).into(),
            car: car.clone(),
            // Keep the other cars stationary: moving cars change shared road
            // material even in hotlap, which is a real physical interaction.
            skill: (*id == crate::physics::world::IDS[0]).then_some(100),
        })
        .collect();
    let mut solo =
        World::construct(&track, &roster[..1], 0, Default::default(), 0, None, false).unwrap();
    let mut field =
        World::construct(&track, &roster, 0, Default::default(), 0, None, false).unwrap();
    for w in [&mut solo, &mut field] {
        ai_module::select(w, &track, AiModule::Gr2).unwrap();
        w.hotlap = true; // Isolate roster size from awareness and body contact.
    }
    for tick in 0..600 {
        step::advance(&mut solo, &[[false; 4]]).unwrap();
        step::advance(&mut field, &[[false; 4]; 4]).unwrap();
        assert_eq!(
            solo.ai_applied[0], field.ai_applied[0],
            "controls at {tick}"
        );
        assert_eq!(
            solo.cars[0].state.raw, field.cars[0].state.raw,
            "physics at {tick}"
        );
    }
}

#[test]
fn gr2_corridor_planning_preserves_authored_edges_and_rejects_impossible_width() {
    use crate::physics::gr2_ai::{self, corridor};
    let mut track = Track::decode(fixture()).unwrap();
    let g = track.gr2.as_mut().unwrap();
    g.racing = vec![[100., 100.], [100., 130.], [130., 130.], [130., 100.]];
    g.racing_guidance = vec![
        [315., 0., 8.],
        [45., 0., 8.],
        [135., 0., 8.],
        [225., 0., 8.],
    ];
    let authored = gr2_ai::Route::new(&g.racing, &g.racing_guidance).unwrap();
    let mut world = World::construct(
        &track,
        &[participant()],
        0,
        Default::default(),
        0,
        None,
        false,
    )
    .unwrap();
    world.objects = vec![crate::physics::records::ObjectRecord::default(); 6].into();
    let planned = gr2_ai::Context::new(&track, &world).unwrap();
    assert_eq!(
        serde_json::to_value(&authored.corridor).unwrap(),
        serde_json::to_value(&planned.route.corridor).unwrap()
    );
    assert!(
        planned
            .route
            .samples
            .iter()
            .zip(&authored.samples)
            .any(|(s, a)| {
                (s.position[0] - a.position[0]).hypot(s.position[1] - a.position[1]) > 1.
            })
    );
    for (i, s) in planned.route.samples.iter().enumerate() {
        assert!(
            planned
                .route
                .corridor
                .clearance(&corridor::rectangle(s.position, s.tangent, 1., 2.), i)
                >= 0.3
        );
    }
    track
        .gr2
        .as_mut()
        .unwrap()
        .racing_guidance
        .iter_mut()
        .for_each(|g| {
            g[1] = -0.5;
            g[2] = 0.5;
        });
    assert!(
        gr2_ai::Context::new(&track, &world)
            .unwrap_err()
            .to_string()
            .contains("too narrow")
    );
    track.gr2.as_mut().unwrap().racing_guidance[0][2] = f32::NAN;
    assert!(gr2_ai::Context::new(&track, &world).is_err());
}

#[test]
fn gr2_corridor_prediction_brakes_outward_drift_without_moving_the_car() {
    use crate::physics::{
        ai_module::{self, AiModule},
        gr2_ai,
    };
    let mut track = Track::decode(fixture()).unwrap();
    let g = track.gr2.as_mut().unwrap();
    g.racing = vec![[100., 100.], [100., 150.], [150., 150.], [150., 100.]];
    g.racing_guidance = vec![
        [315., -5., 5.],
        [45., -5., 5.],
        [135., -5., 5.],
        [225., -5., 5.],
    ];
    let mut p = participant();
    p.skill = Some(100);
    let mut world = World::construct(&track, &[p], 0, Default::default(), 0, None, false).unwrap();
    world.objects = vec![crate::physics::records::ObjectRecord::default(); 6].into();
    ai_module::select(&mut world, &track, AiModule::Gr2).unwrap();
    let sample = world.gr2_ai.as_ref().unwrap().route.samples[20].clone();
    let n = [sample.tangent[1], -sample.tangent[0]];
    let mut car = world.cars[0].clone();
    car.state.set_vec(
        0x58,
        [
            sample.position[0] + n[0] * 3.7,
            15.,
            sample.position[1] + n[1] * 3.7,
        ],
    );
    car.state.set_vec(0x7c, [n[0], 0., n[1]]);
    car.state.set_vec(0x88, [0., 1., 0.]);
    car.state
        .set_vec(0x94, [sample.tangent[0], 0., sample.tangent[1]]);
    car.state.set_vec(
        0x64,
        [
            sample.tangent[0] * 15. + n[0] * 8.,
            0.,
            sample.tangent[1] * 15. + n[1] * 8.,
        ],
    );
    let position = car.state.vec(0x58);
    let (action, _) = gr2_ai::decide(&mut car, 0, &mut world).unwrap();
    assert!(world.gr2_ai.as_ref().unwrap().drivers[0].boundary_active);
    assert_eq!(action, 0);
    assert_eq!(car.state.vec(0x58), position);
}

#[test]
fn gr2_corridor_short_native_crest_previews_landing_direction_before_takeoff() {
    use crate::physics::{
        ai_module::{self, AiModule},
        gr2_ai,
    };
    let mut track = Track::decode(fixture()).unwrap();
    let g = track.gr2.as_mut().unwrap();
    g.racing = vec![[100., 100.], [100., 130.], [130., 130.], [130., 100.]];
    g.racing_guidance = vec![
        [315., -5., 5.],
        [45., -5., 5.],
        [135., -5., 5.],
        [225., -5., 5.],
    ];
    let mut p = participant();
    p.skill = Some(100);
    let mut world = World::construct(&track, &[p], 0, Default::default(), 0, None, false).unwrap();
    world.objects = vec![crate::physics::records::ObjectRecord::default(); 6].into();
    // A one-cell crest in a native 256x256 float heightmap, not a GR1 conversion.
    let mut heights = vec![0u8; 256 * 256 * 4];
    for x in 0..256 {
        heights[(121 * 256 + x) * 4..(121 * 256 + x) * 4 + 4]
            .copy_from_slice(&0.15f32.to_le_bytes());
    }
    world.heightmap = Heightmap::new(&heights, 255.).unwrap().into();
    ai_module::select(&mut world, &track, AiModule::Gr2).unwrap();
    let route = &world.gr2_ai.as_ref().unwrap().route;
    let crest = route.samples.iter().position(|s| s.crest > 0.1).unwrap();
    let start = (crest + route.samples.len() - 2) % route.samples.len();
    let s = route.samples[start].clone();
    let ordinary_target = route.position(s.distance + 2.5 + 25. * 0.18);
    let mut car = world.cars[0].clone();
    car.state.set_vec(0x58, [s.position[0], 2., s.position[1]]);
    car.state.set_vec(0x7c, [s.tangent[1], 0., -s.tangent[0]]);
    car.state.set_vec(0x88, [0., 1., 0.]);
    car.state.set_vec(0x94, [s.tangent[0], 0., s.tangent[1]]);
    car.state
        .set_vec(0x64, [s.tangent[0] * 25., 0., s.tangent[1] * 25.]);
    gr2_ai::decide(&mut car, 0, &mut world).unwrap();
    let target = world.gr2_ai.as_ref().unwrap().drivers[0].target;
    assert!((target[0] - ordinary_target[0]).hypot(target[1] - ordinary_target[1]) > 1.);
}

#[test]
fn scenery_observation_does_not_change_native_world_or_contact_response() {
    let t = Track::decode(fixture()).unwrap();
    let mut plain =
        World::construct(&t, &[participant()], 0, Default::default(), 0, None, false).unwrap();
    let mut observed = plain.clone();
    observed.observe_scenery = true;
    let mut car = plain.cars[0].clone();
    let o = plain
        .objects
        .iter()
        .find(|o| crate::gr2_objects::get(o.raw[0]).is_some())
        .unwrap();
    let bounds = crate::gr2_objects::get(o.raw[0]).unwrap().styles[0].colliders()[0];
    car.state.set_vec(
        0x58,
        crate::gr2_objects::point([bounds.max[0] + 0.2, 0.3, 0.], o.vec(4), o.vec(16)),
    );
    car.state
        .set_vec(0x64, crate::gr2_objects::vector([-20., 0., 0.], o.vec(16)));
    let mut other = car.clone();
    crate::physics::objects::car_dispatch(&mut car, &mut plain);
    crate::physics::objects::car_dispatch(&mut other, &mut observed);
    assert_eq!(car, other);
    crate::assert_same_fields!(plain, observed);
    assert!(!observed.scenery_contacts.is_empty());
    assert!(plain.scenery_contacts.is_empty());
}

#[test]
fn full_resolution_world_contact_material_edits_and_restore_are_lossless() {
    let mut t = Track::decode(fixture()).unwrap();
    let native = t.gr2.as_mut().unwrap();
    native.racing = (0..25)
        .map(|i| [if i % 2 == 0 { 5. } else { 250. }, 5. + i as f32 * 10.])
        .collect();
    native.pit_line = vec![[250., 230.], [250., 235.], [240., 240.]];
    let source_racing = native.racing.clone();
    let p = participant();
    let mut w = World::construct(&t, &[p], 1, Default::default(), 0, None, false).unwrap();
    assert!(w.ai_racing.len() > 256);
    assert!(
        w.ai_entry > 255,
        "GR2 pit entry must not wrap to a byte index"
    );
    assert!(w.ai_exit > 255);
    assert_eq!(t.gr2.as_ref().unwrap().racing, source_racing);
    assert_eq!(w.ai_pit.first().unwrap()[0], 250.);
    assert_eq!(w.ai_pit.last().unwrap()[2], 240.);
    for &p in w.ai_racing.iter().chain(w.ai_pit.iter()) {
        assert_eq!(p[1], w.heightmap.height(p, true));
    }
    assert_eq!(w.material.len(), 2048 * 2048);
    assert_eq!(w.material[2001 * 2048 + 1999], 0);
    assert_eq!(w.material[2001 * 2048 + 1998], 2);
    assert_eq!(w.drawing.cell, 255. / 2048.);
    assert!(w.cars[0].state.vec(0x58)[1] > 14.4);
    let pristine = w.clone();
    let index = 2001 * 2048 + 1998;
    let mut tyre_car = w.cars[0].clone();
    let point = [1998.5 * w.drawing.cell, 14.4, 2001.5 * w.drawing.cell];
    tyre_car.state.set_vec(0x64, [20., 0., 0.]);
    tyre_car.state.set(0xa0, 30.);
    for wheel in 0..4 {
        tyre_car.set_point(wheel, point);
        tyre_car.state.set(0xa4 + 4 * wheel, 1.);
        tyre_car.state.set(0xbc + 4 * (wheel / 2), 10.);
        tyre_car.state.raw[0xe4 + wheel] = 0;
    }
    crate::physics::wheel::update(&tyre_car, &mut w, 20.).unwrap();
    assert!(
        w.material[index] > 2,
        "Tyre must paint the full-resolution contact cell"
    );
    let painted = w.material[index];
    let saved = w.fields();
    let restored = persistence::restore_binary(&pristine, saved.clone()).unwrap();
    assert_eq!(restored.fields(), saved);
    assert_eq!(restored.heightmap.samples, t.heights);
    assert_eq!(restored.material[index], painted);
    assert_eq!(restored.material[index + 1], 0);
    let mut wrong = saved;
    wrong.get_mut("/world/heights").unwrap().data[0] ^= 1;
    assert!(persistence::restore_binary(&pristine, wrong).is_err());

    // The fast contiguous depth encoder must retain every little-endian value,
    // including changed values when the capture allocation is reused.
    for (i, depth) in w.drawing.depth.iter_mut().enumerate() {
        *depth = (i as u16).wrapping_mul(257);
    }
    let schema = crate::recording::Schema::new(&w);
    let image = schema.capture(&w, &serde_json::Value::Null).unwrap();
    assert_eq!(schema.decode_binary(&image).unwrap().0, w.fields());
    w.drawing.depth[2048 * 2048 - 1] = 0x1234;
    let image = schema
        .capture_into(&w, &serde_json::Value::Null, image)
        .unwrap();
    assert_eq!(schema.decode_binary(&image).unwrap().0, w.fields());
}

fn participant() -> Participant {
    let mut d = Definition::default();
    d.set_vec(0x10, [1., 0.5, 2.]);
    for i in 0..14 {
        d.set(0x2c + i * 4, 2.);
        d.set(0x64 + i * 4, 0.1);
    }
    for (i, p) in [
        [1., -0.3, 1.5],
        [-1., -0.3, 1.5],
        [1., -0.3, -1.5],
        [-1., -0.3, -1.5],
    ]
    .into_iter()
    .enumerate()
    {
        d.set_vec(0x504 + i * 12, p);
        d.set(0x1c + i * 4, 0.3);
    }
    for (o, v) in [
        (0x9c, 0.1),
        (0xa0, 60.),
        (0xa4, 10.),
        (0xa8, 100.),
        (0xac, 0.5),
        (0xb0, 100.),
        (0xb4, 1.),
    ] {
        d.set(o, v);
    }
    Participant {
        id: "Player".into(),
        car: crate::assets::car::Car {
            name: "Synthetic".into(),
            hd: None,
            hd_warning: None,
            definition: d,
        },
        skill: None,
    }
}

fn with_pit_crews(count: u32) -> Vec<u8> {
    let source = fixture();
    let sizes: Vec<_> = source[15..95]
        .as_chunks::<8>()
        .0
        .iter()
        .map(|b| u64::from_le_bytes(*b) as usize)
        .collect();
    let start = 95 + sizes[..2].iter().sum::<usize>();
    let end = start + sizes[2];
    let mut section = count.to_le_bytes().to_vec();
    for i in 0..count {
        section.push(1);
        for f in [20.25 + i as f32 * 25., 40.5, 90.] {
            section.extend(f.to_le_bytes());
        }
        section.push(0);
    }
    let mut result = source[..start].to_vec();
    result[31..39].copy_from_slice(&(section.len() as u64).to_le_bytes());
    result.extend(section);
    result.extend(&source[end..]);
    result
}

#[test]
fn eight_starts_reverse_order_and_eight_crews_preserve_authored_poses() {
    let mut track = Track::decode(&with_pit_crews(8)).unwrap();
    track.validate_handling().unwrap();
    assert_eq!(track.pits.len(), 8);
    assert_eq!(track.gr2.as_ref().unwrap().pits[7], [195.25, 40.5, 0.]);
    let starts: Vec<_> = (0..8).map(|i| track.pose(i)).collect();
    track.reverse().unwrap();
    for i in 0..8 {
        assert_eq!(track.pose(i).0, starts[7 - i].0);
        assert_eq!(track.pose(i).1, std::f32::consts::PI);
    }
    assert_eq!(
        track.gr2.as_ref().unwrap().pits[7],
        [195.25, 40.5, std::f32::consts::PI]
    );
    assert!(Track::decode(&with_pit_crews(9)).is_err());
}

#[test]
fn eight_driver_grid_service_and_checkpoint_continue_without_extended_mode() {
    use crate::physics::{pits, step, world::IDS};
    let track = Track::decode(&with_pit_crews(8)).unwrap();
    let participants: Vec<_> = IDS[..8]
        .iter()
        .map(|id| {
            let mut p = participant();
            p.id = (*id).into();
            p
        })
        .collect();
    let grid: Vec<_> = (0..8).rev().collect();
    let mut world = World::construct_with_grid(
        &track,
        &participants,
        1,
        Default::default(),
        None,
        StartingGrid {
            start: 0,
            order: &grid,
            extended: false,
        },
    )
    .unwrap();
    assert!(world.start_grid.is_none());
    assert!(world.pit_traffic.is_none());
    for (i, car) in world.cars.iter().enumerate() {
        assert_eq!(car.state.vec(0x58)[0], track.pose(grid[i]).0[0]);
        assert!(!world.waiting(i) && !world.ghost(i));
    }
    let single = World::construct(
        &track,
        &participants[..1],
        1,
        Default::default(),
        7,
        None,
        false,
    )
    .unwrap();
    assert_eq!(single.cars[0].state.vec(0x58)[0], track.pose(7).0[0]);
    let pristine = world.clone();
    // Exercise independent ownership and service for all eight crews, including
    // the high-byte owner encoding used by drivers seven and eight.
    for (i, car) in world.cars.iter_mut().enumerate() {
        car.state.set_vec(0x58, world.pits[i].vec(0x16c));
        car.state.set_u16(0xe0, 30000);
    }
    let mut cars = std::mem::take(&mut world.cars);
    pits::update(&mut cars, &mut world, &[[false; 4]; 8]).unwrap();
    world.cars = cars;
    for (i, pit) in world.pits.iter().enumerate() {
        assert_eq!(pits::owner(pit), Some(i));
    }
    let saved = world.fields();
    let mut restored = persistence::restore_binary(&pristine, saved.clone()).unwrap();
    assert_eq!(restored.fields(), saved);
    for _ in 0..40 {
        step::advance(&mut world, &[[false; 4]; 8]).unwrap();
        step::advance(&mut restored, &[[false; 4]; 8]).unwrap();
    }
    crate::assert_same_fields!(world, restored);
    for car in &world.cars {
        assert!(
            car.state.u16(0xe0) > 30000,
            "Every crew must refuel its car"
        );
    }
}

#[test]
fn gr2_extended_grid_uses_eight_slots_and_restores_wave_state() {
    use crate::physics::{step, world::IDS};
    let track = Track::decode(fixture()).unwrap();
    let participants: Vec<_> = IDS[..17]
        .iter()
        .map(|id| {
            let mut p = participant();
            p.id = (*id).into();
            p
        })
        .collect();
    assert!(
        World::construct(
            &track,
            &participants[..9],
            1,
            Default::default(),
            0,
            None,
            false
        )
        .is_err()
    );
    let mut w =
        World::construct(&track, &participants, 1, Default::default(), 0, None, true).unwrap();
    let template = w.clone();
    assert_eq!(w.start_grid.as_ref().unwrap().released, 8);
    for i in 8..17 {
        assert_eq!(w.cars[i].state.vec(0x58), w.cars[i % 8].state.vec(0x58));
    }
    for _ in 0..210 {
        step::advance(&mut w, &[[false; 4]; 17]).unwrap();
    }
    assert_eq!(w.start_grid.as_ref().unwrap().released, 16);
    let mut restored = persistence::restore_binary(&template, w.fields()).unwrap();
    for _ in 210..420 {
        step::advance(&mut w, &[[false; 4]; 17]).unwrap();
        step::advance(&mut restored, &[[false; 4]; 17]).unwrap();
    }
    assert_eq!(w.start_grid.as_ref().unwrap().released, 17);
    crate::assert_same_fields!(w, restored);
}

#[test]
fn ai_can_recover_while_targeting_the_seventh_and_eighth_crews() {
    let track = Track::decode(&with_pit_crews(8)).unwrap();
    let mut w = World::construct(
        &track,
        &[participant()],
        1,
        Default::default(),
        0,
        None,
        false,
    )
    .unwrap();
    w.tick = 140;
    let cars = w.cars.clone();
    for crew in [6, 7] {
        let mut car = cars[0].clone();
        car.state.raw[1] = (crew + 3) as u8;
        car.state.set_u32(0xc, 140);
        let (action, _) = crate::physics::ai::decide(&mut car, &cars, 0, &mut w).unwrap();
        assert_eq!(action, -100);
    }
}
