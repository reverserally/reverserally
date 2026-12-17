use reverserally_game::assets::{car, launch, records::read_bounded, track::Track};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};
static NEXT: AtomicUsize = AtomicUsize::new(0);

fn palette_fixture(prefix: &[u8], suffix: &[u8], extra: usize, overstate: u32) -> Vec<u8> {
    let mut bytes = b"RIFF\0\0\0\0PAL ".to_vec();
    bytes.extend(prefix);
    bytes.extend(b"data");
    bytes.extend((1028 + extra as u32 + overstate).to_le_bytes());
    bytes.extend(0x300u16.to_le_bytes());
    bytes.extend(256u16.to_le_bytes());
    for c in 0..=255u8 {
        bytes.extend([c, 255 - c, c ^ 0x55, 0xab]);
    }
    bytes.extend(vec![0; extra]);
    if !extra.is_multiple_of(2) {
        bytes.push(0);
    }
    bytes.extend(suffix);
    let length = bytes.len() as u32 - 8 + overstate;
    bytes[4..8].copy_from_slice(&length.to_le_bytes());
    bytes
}

fn assert_palette(bytes: &[u8]) {
    let expected: Vec<_> = (0..=255u8).map(|c| [c, 255 - c, c ^ 0x55]).collect();
    assert_eq!(car::decode_palette(bytes).unwrap(), expected);
}

#[test]
fn palettes_accept_complete_standard_and_fake_gr2_layouts() {
    // Unknown chunks before/after data, including required odd-byte padding.
    let unknown = b"JUNK\x03\0\0\0abc\0";
    for extra in [0, 1, 4, 8] {
        for (prefix, suffix) in [(&[][..], &[][..]), (unknown.as_slice(), unknown.as_slice())] {
            assert_palette(&palette_fixture(prefix, suffix, extra, 0));
        }
    }
    for prefix in [&[][..], unknown.as_slice()] {
        assert_palette(&palette_fixture(prefix, &[], 0, 4));
    }
}

#[test]
fn palettes_reject_malformed_near_misses() {
    let standard = palette_fixture(&[], &[], 0, 0);
    let fake = palette_fixture(&[], &[], 0, 4);
    for valid in [&standard, &fake] {
        // All proper prefixes, including every partial colour entry, must fail.
        for length in 0..valid.len() {
            assert!(
                car::decode_palette(&valid[..length]).is_err(),
                "prefix {length}"
            );
        }
        for (offset, replacement) in [(0, b'X'), (8, b'X'), (20, 1), (22, 255), (23, 2)] {
            let mut invalid = valid.clone();
            invalid[offset] = replacement;
            assert!(car::decode_palette(&invalid).is_err(), "field {offset}");
        }
        for offset in [4, 16] {
            for size in [
                0u32,
                1024,
                1027,
                1028,
                1029,
                1032,
                1036,
                1040,
                1044,
                u32::MAX,
            ] {
                let mut invalid = valid.clone();
                invalid[offset..offset + 4].copy_from_slice(&size.to_le_bytes());
                if invalid != **valid {
                    assert!(
                        car::decode_palette(&invalid).is_err(),
                        "size {offset}/{size}"
                    );
                }
            }
        }
    }
    // Paired discrepancies of other sizes, extra bytes at EOF, and non-final data.
    for overstate in [1, 2, 3, 5, 8] {
        assert!(car::decode_palette(&palette_fixture(&[], &[], 0, overstate)).is_err());
    }
    for extra in [1, 2, 3, 4, 8] {
        assert!(car::decode_palette(&palette_fixture(&[], &[], extra, 4)).is_err());
    }
    let unknown = b"JUNK\x03\0\0\0abc\0";
    assert!(car::decode_palette(&palette_fixture(&[], unknown, 0, 4)).is_err());
    // A second data chunk must fail even when it has the tolerated final layout.
    for overstate in [0, 4] {
        assert!(car::decode_palette(&palette_fixture(&standard[12..], &[], 0, overstate)).is_err());
    }
    for prefix in [
        &b"JUNK\x03\0\0\0abc"[..],    // Missing odd-byte padding.
        &b"JUNK\xff\xff\xff\xff"[..], // Truncated unknown chunk.
    ] {
        assert!(car::decode_palette(&palette_fixture(prefix, &[], 0, 4)).is_err());
    }
    // Exact RIFF sizes cannot hide a truncated header, payload or odd-byte pad.
    for suffix in [&b"JUN"[..], &b"JUNK\x04\0\0\0abc"[..], &unknown[..11]] {
        assert!(car::decode_palette(&palette_fixture(&[], suffix, 0, 0)).is_err());
    }
    let mut missing = standard[..12].to_vec();
    missing[4..8].copy_from_slice(&4u32.to_le_bytes());
    assert!(car::decode_palette(&missing).is_err());
}

#[test]
fn fake_gr2_palette_selection_preserves_source_identity_and_bytes() {
    use reverserally_game::assets::{palettes, sha256};
    let dir = Scratch::new();
    let root = dir.0.join("palettes/nested");
    fs::create_dir_all(&root).unwrap();
    let path = root.join("Fake GR2 Sat Col.pal");
    let bytes = palette_fixture(&[], &[], 0, 4);
    fs::write(&path, &bytes).unwrap();
    let entries = palettes::discover(&[dir.0.join("palettes")], None).unwrap();
    assert_eq!(entries.len(), 1);
    let selected = palettes::resolve(Some(&entries[0].path), &[], &dir.0).unwrap();
    let palette = palettes::load(&selected).unwrap();
    palette.validate().unwrap();
    assert_eq!(palette.sha256, sha256(&bytes));
    assert_eq!(palette.colors, car::decode_palette(&bytes).unwrap());
    assert_eq!(fs::read(path).unwrap(), bytes);
}

fn synthetic_car_pack() -> Vec<u8> {
    use reverserally_game::physics::records::Definition;
    let mut pack = Vec::from(1344u32.to_le_bytes());
    pack.extend(2u32.to_le_bytes());
    for name in [b"Golf".as_slice(), b"Golf_GTi", b"Golf_RC"] {
        let mut definition = Definition::default();
        definition.raw[..name.len()].copy_from_slice(name);
        definition.set_vec(0x10, [1., 1., 2.]);
        definition.set(0xb0, 100.);
        pack.extend(definition.raw);
    }
    pack
}

#[test]
fn nonfinite_legacy_normals_export_finite_fallbacks_without_changing_source() {
    use reverserally_game::{
        assets::{hex, sha256},
        physics::records::Definition,
    };
    let mut d = Definition::from_bytes(&synthetic_car_pack()[8..8 + 1344]).unwrap();
    d.raw[0xbc] = 3;
    d.raw[0xbe] = 3;
    d.raw[0xc1..0xc4].copy_from_slice(&[0, 1, 2]);
    d.set_vec(0x180, [0., 0., 0.]);
    d.set_vec(0x18c, [1., 0., 0.]);
    d.set_vec(0x198, [0., 1., 0.]);
    d.set_vec(0x2f4, [0., 0., -2.]);
    d.set_vec(0x300, [-0., 0., 1.]);
    for bad in [
        f32::from_bits(0xffff_ffff),
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        d.set_vec(0x2e8, [1., bad, -2.]);
        let original = d.raw;
        let car = car::Car::decode(&original).unwrap();
        car.validate_visual().unwrap();
        car.validate_handling().unwrap();
        let decoded = car.decoded_value(0).unwrap();
        let normals: Vec<[f32; 3]> =
            serde_json::from_value(decoded["mesh"]["normals"].clone()).unwrap();
        assert_eq!(normals[0], [0.; 3]);
        assert_eq!(normals[1], [0., 0., -2.]);
        assert_eq!(normals[2][0].to_bits(), (-0.0f32).to_bits());
        assert_eq!(decoded["original_record_hex"], hex(&original));
        assert_eq!(decoded["record_sha256"], sha256(&original));
        assert_eq!(car.definition.raw, original);
        let mut invalid = car.clone();
        invalid.definition.set(0x180, bad);
        assert!(invalid.validate_visual().is_err());
        invalid = car.clone();
        invalid.definition.raw[0xbd] = 1;
        invalid.definition.set(0x450, bad);
        assert!(invalid.validate_visual().is_err());
        assert!(invalid.validate_handling().is_err());
        for offset in [0xb0, 0x1c, 0x504] {
            let mut invalid = d.clone();
            invalid.set(offset, bad);
            assert!(car::Car::decode(&invalid.raw).is_err());
        }
    }
}

#[test]
fn catalog_supplies_instant_estimates_without_changing_or_benchmarking_assets() {
    use reverserally_game::physics::records::Definition;
    let dir = Scratch::new();
    let mut bytes = synthetic_car_pack();
    let mut definition = Definition::from_bytes(&bytes[8..8 + 1344]).unwrap();
    definition.set(0xa8, 123.);
    definition.set(0xb0, 456.);
    for surface in 0..14 {
        definition.set(0x2c + surface * 4, surface as f32);
    }
    for surface in [0, 9, 10, 11, 12] {
        definition.set(0x2c + surface * 4, 1000.);
    }
    bytes[8..8 + 1344].copy_from_slice(&definition.raw);
    // Unsupported cars remain visible but must not influence the rating range.
    bytes[8 + 1344 + 0xb0..8 + 1344 + 0xb4].copy_from_slice(&0_f32.to_le_bytes());
    let path = dir.0.join("test.car");
    fs::write(&path, &bytes).unwrap();
    let menu = reverserally_game::assets::catalog::catalog(&dir.0, &dir.0, None, None);
    assert_eq!(
        menu["cars"][0]["definition_hash"],
        reverserally_game::assets::sha256(&definition.raw)
    );
    let expected = reverserally_game::car_performance::estimate(&car::Car {
        name: "Golf".into(),
        hd: None,
        hd_warning: None,
        definition,
    })
    .unwrap();
    assert_eq!(
        menu["cars"][0]["stats"],
        serde_json::to_value(expected).unwrap()
    );
    assert!(menu["cars"][1].get("error").is_some());
    assert!(menu["cars"][1].get("stats").is_none());
    assert_eq!(fs::read(&path).unwrap(), bytes);
}

#[test]
fn car_pack_uses_declared_records_and_ignores_trailing_bytes() {
    let bytes = synthetic_car_pack();
    let end = 8 + 2 * 1344;
    let expected = car::decode_pack(&bytes[..end]).unwrap();
    for tail in [
        vec![],
        vec![0xab],
        vec![0xff; 1343],
        bytes[end..].to_vec(),
        vec![0xff; 1344],
    ] {
        let mut pack = bytes[..end].to_vec();
        pack.extend(tail);
        let before = pack.clone();
        let decoded = car::decode_pack(&pack).unwrap();
        assert_eq!(decoded.len(), 2);
        for (actual, expected) in decoded.iter().zip(&expected) {
            assert_eq!(actual.name, expected.name);
            assert_eq!(actual.definition, expected.definition);
        }
        assert_eq!(pack, before);
        assert!(car::select(&decoded, Some("Golf_RC"), None).is_err());
        assert!(car::select(&decoded, None, Some(2)).is_err());
    }
    for length in [0, 4, 7, 8, 8 + 1344, end - 1] {
        assert!(car::decode_pack(&bytes[..length]).is_err());
    }
    for (stride, count) in [(1343u32, 2u32), (1345, 2), (1344, 0), (1344, u32::MAX)] {
        let mut invalid = bytes.clone();
        invalid[..4].copy_from_slice(&stride.to_le_bytes());
        invalid[4..8].copy_from_slice(&count.to_le_bytes());
        assert!(car::decode_pack(&invalid).is_err());
    }
    // Trailing data must not mask a malformed declared car.
    let mut invalid = bytes;
    invalid[8 + 1344 + 0xb0..8 + 1344 + 0xb4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(car::decode_pack(&invalid).is_err());
}

#[test]
fn car_pack_trailer_does_not_add_menu_or_roster_entries() {
    let dir = Scratch::new();
    let bytes = synthetic_car_pack();
    fs::write(dir.0.join("test.car"), &bytes).unwrap();
    let menu = reverserally_game::assets::catalog::catalog(&dir.0, &dir.0, None, None);
    assert_eq!(menu["warnings"], serde_json::json!([]));
    let cars = menu["cars"].as_array().unwrap();
    assert_eq!(cars.len(), 2);
    assert_eq!(cars[0]["name"], "Golf");
    assert_eq!(cars[1]["name"], "Golf_GTi");
    assert!(cars.iter().all(|c| c.get("error").is_none()));
    let entry: launch::Entry =
        serde_json::from_value(serde_json::json!({"car":"test.car","car_name":"Golf_GTi"}))
            .unwrap();
    let (roster, metadata) = launch::roster(&[entry], &dir.0, None, true, 0).unwrap();
    assert_eq!(roster[0].car.name, "Golf_GTi");
    assert_eq!(metadata[0].car_index, 1);
    assert_eq!(
        metadata[0].pack_sha256,
        Some(reverserally_game::assets::sha256(&bytes))
    );
}

#[test]
fn roster_captures_explicit_short_names_and_supplies_cli_defaults() {
    let dir = Scratch::new();
    fs::write(dir.0.join("test.car"), synthetic_car_pack()).unwrap();
    let mut entry = serde_json::json!({"car":"test.car", "car_index":0, "name":"Full name"});
    let (_, metadata) = launch::roster(
        &[serde_json::from_value(entry.clone()).unwrap()],
        &dir.0,
        None,
        true,
        0,
    )
    .unwrap();
    assert_eq!(metadata[0].short_name, "P01");
    entry["short_name"] = serde_json::json!("Åß3");
    let (_, metadata) = launch::roster(
        &[serde_json::from_value(entry).unwrap()],
        &dir.0,
        None,
        true,
        0,
    )
    .unwrap();
    assert_eq!(metadata[0].short_name, "Åß3");
    assert_eq!(metadata[0].label, "Full name");
}

#[test]
fn lap_length_matches_gr1_editor() {
    use reverserally_game::assets::track::calculated_lap_length_meters as length;
    // Match TrackEditor, including its integer conversion.
    assert_eq!(length(&[], 100), 0);
    assert_eq!(length(&[[0, 0]], 100), 0);
    assert_eq!(length(&[[0, 0], [1024, 0]], 100), 200);
    assert_eq!(
        length(&[[0, 0], [1024, 0], [1024, 1024], [0, 1024]], 100),
        400
    );
    assert_eq!(length(&[[0, 0], [3, 4]], 255), 2);
    assert_eq!(length(&[[0, 0], [3, 4]], 1), 0);
    // Repeated points contribute zero; closure is included only once.
    assert_eq!(length(&[[0, 0], [0, 0], [1024, 0], [0, 0]], 100), 200);
}

#[test]
fn kilometer_laps_match_original_conversion_and_reject_invalid_distances() {
    use reverserally_game::assets::track::kilometer_laps;
    for (km, meters, expected) in [
        (1, 279, 4),
        (3, 279, 11),
        (1, 250, 5),
        (1, 1000, 2),
        (1, 1001, 1),
        (999, 279, 3581),
    ] {
        assert_eq!(kilometer_laps(km, meters).unwrap(), expected);
    }
    for (km, meters) in [(0, 279), (1000, 279), (1, 0), (999, 1)] {
        assert!(kilometer_laps(km, meters).is_err());
    }
}
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "native-assets-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        // A failed cleanup must not panic again while a test failure unwinds.
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn dense_preview_exports_can_exceed_the_disposable_cache_size() {
    use reverserally_game::assets::visual::read_preview;
    use std::io::Write;
    let dir = Scratch::new();
    let path = dir.0.join("preview.json");
    let mut file = std::io::BufWriter::new(fs::File::create(&path).unwrap());
    let spaces = [b' '; 64 * 1024];
    for _ in 0..2048 {
        file.write_all(&spaces).unwrap();
    }
    file.write_all(b"{\"track\":true}").unwrap();
    file.flush().unwrap();
    assert!(file.get_ref().metadata().unwrap().len() > 128 * 1024 * 1024);
    let loaded: serde_json::Value = read_preview(&path).unwrap();
    assert_eq!(loaded["track"], true);
}

#[test]
fn malformed_assets_are_errors_not_panics() {
    for n in 0..2048 {
        let bytes = vec![255; n];
        assert!(Track::decode(&bytes).is_err());
        assert!(car::decode_pack(&bytes).is_err());
        assert!(car::decode_palette(&bytes).is_err());
    }
    let dir = Scratch::new();
    let path = dir.0.join("bounded");
    fs::write(&path, [1; 9]).unwrap();
    assert!(read_bounded(&path, 8).is_err());
    assert_eq!(read_bounded(&path, 9).unwrap().len(), 9);
}
#[test]
fn roster_rejects_duplicate_unknown_null_and_wrong_types() {
    for input in [
        r#"{"car":"a","car":"b"}"#,
        r#"{"car":"a","unknown":1}"#,
        r#"{"car":"a","skill":null}"#,
        r#"{"car":"a","short_name":null}"#,
        r#"{"car":"a","short_name":123}"#,
        r#"{"car":"a","consistency":null}"#,
        r#"{"car":"a","consistency":1.5}"#,
        r#"{"car":"a","consistency":-1}"#,
        r#"{"car":"a","aggression":null}"#,
        r#"{"car":"a","aggression":1.5}"#,
        r#"{"car":"a","aggression":-1}"#,
        r#"{"car":"a","car_index":true}"#,
        r#"{"car":"a","car_index":-1}"#,
        r#"{"car":"a","primary_color":[true,0,0]}"#,
    ] {
        assert!(
            serde_json::from_str::<launch::Entry>(input).is_err(),
            "{input}"
        );
    }
    assert_eq!(
        serde_json::from_str::<launch::Paint>(r##""#Ffa001""##)
            .unwrap()
            .rgb()
            .unwrap(),
        [255, 160, 1]
    );
    assert!(
        serde_json::from_str::<launch::Paint>(r#""aaaaé""#)
            .unwrap()
            .rgb()
            .is_err()
    );
    for input in [
        r#"{"car":"a","car_index":0,"skill":100}"#,
        r#"{"car":"a","car_index":0,"controller":"ai","skill":201}"#,
        r#"{"car":"a","car_index":0,"controller":"ai","consistency":11}"#,
        r#"{"car":"a","car_index":0,"controller":"ai","aggression":0}"#,
        r#"{"car":"a","car_index":0,"controller":"ai","aggression":11}"#,
        r#"{"car":"a","car_index":0,"short_name":"AB"}"#,
        r#"{"car":"a","car_index":0,"short_name":"ABCD"}"#,
        r#"{"car":"a","car_index":0,"short_name":"A B"}"#,
        r#"{"car":"a","car_name":""}"#,
        r#"{"car":"a","car_index":0,"car_name":"Formula"}"#,
    ] {
        let e = serde_json::from_str::<launch::Entry>(input).unwrap();
        assert!(launch::roster(&[e], std::path::Path::new("."), None, true, 0).is_err());
    }
}
