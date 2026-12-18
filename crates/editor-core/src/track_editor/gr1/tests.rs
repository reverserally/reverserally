use super::*;
use std::path::Path;

fn source() -> Track {
    Track::decode(
        &std::fs::read(Path::new(env!("GAME_ROOT")).join("assets/tracks/RR/kaward.trk")).unwrap(),
    )
    .unwrap()
}

/// Convert a bundled course with road-edge corridors and retain its GR1 routes.
pub(in crate::track_editor) fn converted(name: &str) -> (Gr2, Vec<[f32; 2]>, Vec<[f32; 2]>) {
    let bytes =
        std::fs::read(Path::new(env!("GAME_ROOT")).join(format!("assets/tracks/RR/{name}.trk")))
            .unwrap();
    let document = import(&bytes, name, &[], &Control::default())
        .unwrap()
        .document;
    let [line, pit] = routes(&Track::decode(&bytes).unwrap());
    (document, line, pit)
}

/// The default spread of RR's own pack.
pub(in crate::track_editor) fn rr_cars() -> (Vec<CalibrationCar>, Vec<Car>) {
    let dir = Path::new(env!("GAME_ROOT")).join("assets/cars/RR");
    let listed = calibration_cars(&[&dir], None);
    let chosen: Vec<_> = default_calibration(&listed)
        .into_iter()
        .map(|i| listed[i].clone())
        .collect();
    let cars = load_calibration(&chosen).unwrap();
    (chosen, cars)
}

#[test]
fn anime_materials_merge_before_winner_selection_and_preserve_axes_and_ties() {
    let mut land = vec![2; 512 * 512];
    land[3 * 512 + 5] = 0;
    let mut coverage = vec![0; SURFACE_SIDE * SURFACE_SIDE * 16];
    for pixel in coverage.as_chunks_mut::<16>().0 {
        pixel[2] = 255;
    }
    let index = 13 * SURFACE_SIDE + 21;
    // GR1 dirt and loose gravel both map to GR2 gravel and together beat tarmac.
    coverage[index * 16..index * 16 + 16].fill(0);
    coverage[index * 16] = 105;
    coverage[index * 16 + 3] = 75;
    coverage[index * 16 + 5] = 75;
    // Three equal materials: the original source wins, not channel iteration order.
    coverage[(index + 1) * 16..(index + 1) * 16 + 16].fill(0);
    for id in [0, 1, 2] {
        coverage[(index + 1) * 16 + id] = 85;
    }
    let control = Control::default();
    let surface = reconstructed_surface(&coverage, &land, &control).unwrap();
    assert_eq!(surface[index], 3);
    assert_eq!(surface[index + 1], 0);
    assert_eq!(surface[21 * SURFACE_SIDE + 13], 2);
    assert_eq!(surface[index - 1], 2);
    assert!(surface.iter().all(|&v| v < 13));
    let mut textured = surface.clone();
    bake_texture(&mut textured, &land).unwrap();
    // Reconstruction changed this tarmac pixel to gravel. Texturing must not
    // stamp the original tarmac back over that selected boundary.
    assert_eq!(textured[index], 3);
    assert_eq!(textured[index + 1], 0);
    assert!(
        surface
            .iter()
            .zip(&textured)
            .any(|(&before, &after)| before == 2 && after == 3)
    );
    assert!(reconstructed_surface(&coverage[..16], &land, &control).is_err());
    coverage[2] = 254;
    assert!(reconstructed_surface(&coverage, &land, &control).is_err());
    control.cancel();
    assert!(
        reconstructed_surface(&coverage, &land, &control)
            .unwrap_err()
            .to_string()
            .contains("cancelled")
    );
}

#[test]
fn terrain_conversion_maps_all_materials_preserves_axes_and_scales_heights_and_water() {
    let mut track = source();
    track.land.fill(2);
    for id in 0..16 {
        track.land[48 * 512 + 16 + id * 30] = id as u8;
    }
    for z in 0..64 {
        for x in 0..64 {
            track.heights[z * 64 + x] = (x + 2 * z) as u8;
        }
    }
    track.water = 128;
    track.rotation = -45;
    let imported = convert(&track, "Terrain").unwrap();
    let doc = imported.document;
    let expected: [&[u8]; 16] = [
        &[0],
        &[1],
        &[2, 3],
        &[2, 3],
        &[5],
        &[2, 3],
        &[4],
        &[6],
        &[7],
        &[9],
        &[11],
        &[10],
        &[8],
        &[2, 3],
        &[2, 3],
        &[2, 3],
    ];
    for (id, expected) in expected.iter().enumerate() {
        for z in 192..196 {
            for x in (16 + id * 30) * 4..(16 + id * 30) * 4 + 4 {
                assert!(expected.contains(&doc.surface(x, z)), "GR1 surface {id}");
            }
        }
    }
    assert_ne!(doc.surface(192, 64), 0); // Not transposed.
    for (x, z) in [(0, 0), (255, 0), (0, 255), (255, 255), (27, 183)] {
        let expected = (x as f32 + 2. * z as f32) * 63. / 255. / 360.;
        assert!((doc.height(x, z) - expected).abs() < 1e-6);
    }
    assert_eq!(doc.water(), 91);
    assert_eq!(&doc.sections[0][2..4], &45u16.to_le_bytes());
    assert!(imported.notes.iter().any(|n| n.contains("loose-gravel")));
    assert!(
        imported
            .notes
            .iter()
            .any(|n| n.contains("reserved GR1 paint"))
    );
}

#[test]
fn imported_mud_and_ice_use_gr2_endpoints_without_retexturing_saved_pixels() {
    for (authored, source, material) in [(4, 5, 15), (8, 7, 27)] {
        let mut track = self::source();
        track.land.fill(authored);
        let imported = convert(&track, "Endpoint import").unwrap();
        assert!(imported.document.sections[7].iter().all(|&id| id == source));
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("import.track");
        let bytes = super::super::save_as(&imported.document.clone().into(), &path, None).unwrap();
        let reopened = Gr2::open(&path).unwrap();
        assert!(reopened.same_content(&imported.document));
        let converted = Track::decode(&bytes).unwrap();
        for seed in [0, 1234] {
            let (cells, state) = crate::physics::land::generate(&converted.land, seed).unwrap();
            assert!(cells.iter().all(|&id| id == material));
            assert_eq!(state, seed);
        }
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }
}

#[test]
fn imported_grass_bakes_gr1_world_pattern_at_fourfold_scale_and_survives_save_and_seeds() {
    use crate::physics::world::{Participant, World};
    let mut track = source();
    track.land.fill(2);
    let car = crate::assets::car::decode_pack(include_bytes!(
        "../../../../../assets/cars/RR/ReverseRally.car"
    ))
    .unwrap()
    .remove(0);
    let world = World::construct(
        &track,
        &[Participant {
            id: "Player".into(),
            car,
            skill: None,
        }],
        0,
        Default::default(),
        0,
        None,
        false,
    )
    .unwrap();
    assert!(world.material.contains(&16));
    assert!(world.material.iter().any(|id| (8..=10).contains(id)));
    let imported = convert(&track, "Textured grass").unwrap();
    assert!(
        imported
            .document
            .same_content(&convert(&track, "Textured grass").unwrap().document)
    );
    for (i, &pixel) in imported.document.sections[7].iter().enumerate() {
        let source = i / SURFACE_SIDE / 4 * 512 + i % SURFACE_SIDE / 4;
        assert_eq!(pixel, if world.material[source] == 16 { 3 } else { 2 });
    }
    let directory =
        std::env::temp_dir().join(format!("rr-gr1-texture-{}", crate::profiles::new_id()));
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("grass.track");
    let bytes = super::super::save_as(&imported.document.clone().into(), &path, None).unwrap();
    let reopened = Gr2::open(&path).unwrap();
    assert!(reopened.same_content(&imported.document));
    let converted = Track::decode(&bytes).unwrap();
    let generated = crate::physics::land::generate(&converted.land, 0).unwrap();
    assert_eq!(generated.1, 0);
    assert_eq!(
        crate::physics::land::generate(&converted.land, 999).unwrap(),
        (generated.0.clone(), 999)
    );
    for (&pixel, &material) in reopened.sections[7].iter().zip(&generated.0) {
        assert_eq!(material, if pixel == 3 { 16 } else { 8 });
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[test]
fn all_supported_scenery_converts_and_unrepresentable_data_is_reported_or_rejected() {
    let mut track = source();
    track.objects.truncate(6);
    for kind in (1..=36).filter(|&k| k != 33) {
        track.objects.push(crate::assets::track::Object {
            kind,
            auxiliary: 1,
            x: 512,
            z: 512,
            angle: 12345,
        });
    }
    track.limiters = vec![[1, 2, 3, 4]];
    let imported = convert(&track, "Catalogue").unwrap();
    assert!(imported.document.defaults().use_gr1_objects);
    assert_eq!(
        imported.document.count(Layer::Objects),
        35 + track.pits.len()
    );
    assert_eq!(imported.document.record(Layer::Objects, 34).style, 3);
    assert!(imported.notes.iter().any(|n| n.contains("approximate GR2")));
    assert!(
        imported
            .notes
            .iter()
            .any(|n| n.contains("limiter lines omitted"))
    );
    assert!(imported.notes.iter().any(|n| n.contains("Auxiliary bytes")));
    assert!(imported.document.polygons().unwrap().is_empty());
    Track::decode(&imported.document.encode().unwrap()).unwrap();
    track.objects[6].kind = 33;
    assert!(convert(&track, "Bad").is_err());
    track.objects[6].kind = 1;
    track.objects[6].x = 1025;
    assert!(convert(&track, "Bad").is_err());
    track.objects[6].x = 512;
    track.checkpoints[0] = [5, 5, 5, 5];
    assert!(convert(&track, "Bad").is_err());
}

#[test]
fn long_routes_are_bounded_and_open_resampling_keeps_endpoints() {
    let mut track = source();
    track.pit_line = vec![[100, 100], [100, 200], [200, 200]];
    track.ai_line = (0..600)
        .map(|i| {
            let angle = i as f32 * std::f32::consts::TAU / 600.;
            [
                (512. + 300. * angle.cos()) as u16,
                (512. + 300. * angle.sin()) as u16,
            ]
        })
        .collect();
    let imported = convert(&track, "Long route").unwrap();
    assert_eq!(imported.document.count(Layer::Racing), 255);
    assert!(imported.notes.iter().any(|n| n.contains("300 to 255")));
    for i in 0..255 {
        let r = imported.document.record(Layer::Racing, i);
        assert!(r.values.iter().all(|v| v.is_finite()));
        assert!(r.values[3] <= 0. && r.values[4] >= 0. && r.values[3] < r.values[4]);
        let before = imported.document.record(Layer::Racing, (i + 254) % 255);
        let after = imported.document.record(Layer::Racing, (i + 1) % 255);
        let dx = after.values[0] - before.values[0];
        let dz = after.values[1] - before.values[1];
        let heading = r.values[2].to_radians();
        assert!((heading.sin() * dx + heading.cos() * dz) / dx.hypot(dz) > 0.99999);
    }
    assert_eq!(imported.document.count(Layer::PitRoute), 2);
    for (i, heading) in [45., 45.].into_iter().enumerate() {
        assert!((imported.document.record(Layer::PitRoute, i).values[2] - heading).abs() < 0.0001);
    }
    let points = [[0., 0.], [0., 0.], [10., 0.], [10., 10.]];
    let open = resample(&points, 5, false);
    assert_eq!(
        open,
        vec![[0., 0.], [5., 0.], [10., 0.], [10., 5.], [10., 10.]]
    );
    assert_eq!(resample(&[[3., 4.]; 4], 3, true), vec![[3., 4.]; 3]);
}

#[test]
fn thinning_preserves_order_short_routes_and_pit_endpoints() {
    let points: Vec<_> = (0..10).map(|i| [i as f32, 10.]).collect();
    assert_eq!(
        thin(&points, true),
        [points[0], points[2], points[4], points[6], points[8]]
    );
    assert_eq!(thin(&points[..9], true), thin(&points, true));
    assert_eq!(
        thin(&points, false),
        [
            points[0], points[2], points[4], points[6], points[8], points[9]
        ]
    );
    assert_eq!(thin(&points[..9], false), thin(&points, true));
    assert_eq!(thin(&points[..5], true), [points[0], points[2], points[4]]);
    for n in 0..=4 {
        assert_eq!(thin(&points[..n], true), points[..n]);
    }
    for n in 0..=2 {
        assert_eq!(thin(&points[..n], false), points[..n]);
    }
}

// Independent minimal GR1 writer exercises all admitted headers and the bounded reader.
pub(in crate::track_editor) fn legacy_bytes(version: u16) -> Vec<u8> {
    let mut out = Vec::new();
    if version != 0 {
        out.extend(version.to_le_bytes());
        out.extend(b"GR");
    }
    let boundary = out.len();
    out.extend(0u32.to_le_bytes());
    out.extend([140, 40]);
    out.extend(57i16.to_le_bytes());
    out.extend((-15i16).to_le_bytes());
    if version >= 0x105 {
        out.extend([100, 1]);
    }
    let runs: Vec<_> = (0..64)
        .map(|_| (4095u16 << 4) | 2)
        .chain(std::iter::once((64u16 << 4) | 2))
        .collect();
    if matches!(version, 0 | 0x102) {
        out.extend((runs.len() as u16).to_le_bytes());
    } else {
        out.extend((runs.len() as u32).to_le_bytes());
    }
    for run in runs {
        out.extend(run.to_le_bytes());
    }
    out.extend(4096u16.to_le_bytes());
    out.extend([128; 4096]);
    out.push(6);
    if version != 0 {
        out.push(0);
    }
    for i in 0..6 {
        out.extend([0, 0]);
        for v in [450u16 + (i % 2) * 40, 500 - (i / 2) * 40, 12345] {
            out.extend(v.to_le_bytes());
        }
    }
    out.extend([0, 0]); // Pit and checkpoint counts.
    if version == 0x120 {
        out.push(0);
    }
    if version == 0 {
        out.push(2);
        out.extend([1u16, 2, 3, 4].into_iter().flat_map(u16::to_le_bytes));
    } else {
        out.extend(0u16.to_le_bytes());
    }
    out.push(0); // Pit route.
    let marker = if version == 0 { 0xff } else { 0 };
    out.extend([marker; 2]);
    let mut author = [0; 30];
    author[..4].copy_from_slice(b"Ren\xe9");
    out.extend(author);
    out.extend([0; 500]);
    out.extend([marker; 2]);
    if version == 0 {
        out.extend(700u16.to_le_bytes());
    } else {
        out.extend(0u32.to_le_bytes());
    }
    let length = out.len() as u32;
    out[boundary..boundary + 4].copy_from_slice(&length.to_le_bytes());
    out.extend(b"saved-record trailer");
    out
}

#[test]
fn all_gr1_versions_import_without_touching_original_and_save_as_gr2() {
    // Only decoding differs by version: conversion reads the decoded course.
    for version in [0, 0x102, 0x103, 0x105, 0x10a, 0x110, 0x120] {
        let bytes = legacy_bytes(version);
        let track = Track::decode(&bytes).unwrap();
        track.validate_handling().unwrap();
        assert_eq!(track.author, "René", "version {version:#x}");
        assert_eq!(track.objects.len(), 6, "version {version:#x}");
        assert!(
            track.raw.len() > track.main_end,
            "version {version:#x} must keep its saved-record trailer"
        );
        for n in [0, 1, 10, 100, bytes.len() - 50] {
            assert!(import(&bytes[..n], "Bad", &[], &Control::default()).is_err());
        }
    }
    let bytes = legacy_bytes(0x120);
    let root = std::env::temp_dir().join(crate::profiles::new_id());
    std::fs::create_dir(&root).unwrap();
    let source = root.join("Original.trk");
    let destination = root.join("Converted.track");
    std::fs::write(&source, &bytes).unwrap();
    let imported = import(
        &std::fs::read(&source).unwrap(),
        "Converted",
        &[],
        &Control::default(),
    )
    .unwrap();
    assert_eq!(imported.document.text(1), "René");
    assert_eq!(imported.document.count(Layer::Starts), 8);
    assert!(
        imported
            .notes
            .iter()
            .any(|n| n.contains("Saved lap records"))
    );
    assert!(
        super::super::save_as(&imported.document.clone().into(), &source, Some(&bytes)).is_err()
    );
    super::super::save_as(&imported.document.clone().into(), &destination, None).unwrap();
    assert!(
        Gr2::open(&destination)
            .unwrap()
            .same_content(&imported.document)
    );
    assert_eq!(std::fs::read(&source).unwrap(), bytes);
    assert!(
        import(
            &imported.document.encode().unwrap(),
            "Already GR2",
            &[],
            &Control::default()
        )
        .is_err()
    );
    std::fs::remove_file(source).unwrap();
    std::fs::remove_file(destination).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn headerless_gr1_decodes_both_metadata_layouts_and_preserves_record_boundaries() {
    let mut bytes = legacy_bytes(0);
    let full_end = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    let metadata = full_end - 536;
    bytes.truncate(full_end);
    bytes.extend([0; 105]);
    bytes[full_end..full_end + 2].copy_from_slice(&456u16.to_le_bytes());
    bytes[full_end + 14..full_end + 18].copy_from_slice(b"Test");
    bytes.extend(b"opaque trailer");
    for (end, author) in [(full_end, "René"), (metadata + 2, "")] {
        if end != full_end {
            bytes.drain(metadata..full_end - 2);
            bytes[..4].copy_from_slice(&(end as u32).to_le_bytes());
        }
        let track = Track::decode(&bytes).unwrap();
        track.validate_handling().unwrap();
        assert_eq!(track.version, 0);
        assert_eq!((track.zoom, track.finish_line), (105, 1));
        assert_eq!(track.ai_line, [[1, 2], [3, 4]]);
        assert_eq!(track.author, author);
        assert_eq!(track.ai_track_length(), 700);
        assert_eq!(track.main_end, end);
        assert_eq!(track.raw, bytes);
        assert_eq!(track.records().best().unwrap().centiseconds, 456);
        let cleared = track.cleared_records().unwrap();
        assert_eq!(&cleared[..end], &bytes[..end]);
        assert_eq!(&cleared[end + 105..], b"opaque trailer");
        let reset = Track::decode(&cleared).unwrap();
        assert_eq!(reset.course_sha256(), track.course_sha256());
        assert!(reset.records().best().is_none());
        assert!(Track::decode(&bytes[..end - 1]).is_err());
    }

    let mut bad_marker = legacy_bytes(0);
    bad_marker[metadata] = 0;
    assert!(Track::decode(&bad_marker).is_err());
    let mut bad_end = bytes.clone();
    bad_end[..4].copy_from_slice(&((metadata + 3) as u32).to_le_bytes());
    assert!(Track::decode(&bad_end).is_err());
    let mut unknown = legacy_bytes(0x105);
    unknown[..2].copy_from_slice(&0x101u16.to_le_bytes());
    assert!(Track::decode(&unknown).is_err());
}

#[test]
fn gr1_10a_and_110_decode_u32_land_run_count_without_limiter_block() {
    for version in [0x10a, 0x110] {
        let mut bytes = legacy_bytes(version);
        let old_count = u32::from_le_bytes(bytes[16..20].try_into().unwrap()) as usize;
        let mut land = 65536u32.to_le_bytes().to_vec();
        for _ in 0..65536 {
            land.extend(((4u16 << 4) | 2).to_le_bytes());
        }
        bytes.splice(16..20 + old_count * 2, land);
        let main_end = bytes.len() - b"saved-record trailer".len();
        bytes[4..8].copy_from_slice(&(main_end as u32).to_le_bytes());

        let track = Track::decode(&bytes).unwrap();
        track.validate_handling().unwrap();
        assert_eq!(track.version, version);
        assert_eq!((track.zoom, track.finish_line), (100, 1));
        assert_eq!(track.land, vec![2; 512 * 512]);
        assert_eq!(track.heights, vec![128; 4096]);
        assert_eq!(track.objects.len(), 6);
        assert!(track.limiters.is_empty());
        assert_eq!(track.author, "René");
        assert_eq!(track.main_end, main_end);
        assert_eq!(track.raw, bytes);
    }
}
