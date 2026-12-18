use super::*;
use crate::track_editor::History;

fn fixture() -> Document {
    Document::open(&Path::new(env!("GAME_ROOT")).join("assets/tracks/RR/Aragon.track")).unwrap()
}
fn png(image: DynamicImage) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    image.write_to(&mut cursor, ImageFormat::Png).unwrap();
    cursor.into_inner()
}

#[test]
fn surface_png_preserves_every_id_orientation_and_unrelated_sections() {
    let mut source = fixture();
    let pixels = Arc::make_mut(&mut source.sections[7]);
    for (i, v) in pixels.iter_mut().enumerate() {
        *v = ((i % SURFACE_SIDE + i / SURFACE_SIDE * 3) % 14) as u8;
    }
    let bytes = encode(&source, MapFormat::Surface).unwrap();
    let mut target = fixture();
    let before = target.clone();
    let imported = decode(&bytes, MapFormat::Surface, false).unwrap();
    assert_eq!(imported.mapped_pixels, 0);
    imported.apply(&mut target).unwrap();
    assert_eq!(target.sections[7], source.sections[7]);
    for i in 0..target.sections.len() {
        if i != 7 {
            assert_eq!(target.sections[i], before.sections[i]);
        }
    }
    let mut history = History::new(before.clone());
    history.document = target;
    history.commit(before.clone());
    assert!(history.dirty());
    history.undo();
    assert!(history.document.same_content(&before));
    history.redo();
    assert_eq!(history.document.sections[7], source.sections[7]);
    // No-op export/import keeps the full native .track representation.
    let native = before.encode().unwrap();
    let mut roundtrip = before.clone();
    decode(
        &encode(&before, MapFormat::Surface).unwrap(),
        MapFormat::Surface,
        false,
    )
    .unwrap()
    .apply(&mut roundtrip)
    .unwrap();
    assert_eq!(roundtrip.encode().unwrap(), native);
}

#[test]
fn height_float_is_bit_exact_and_png_has_bounded_sixteen_bit_error() {
    let mut source = fixture();
    let samples = Arc::make_mut(&mut source.sections[8]);
    for (i, bytes) in samples.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        bytes.copy_from_slice(&[0f32, -0., 1., 0.12345678, 0.5][i % 5].to_le_bytes());
    }
    let raw = encode(&source, MapFormat::HeightFloat).unwrap();
    let mut roundtrip = fixture();
    decode(&raw, MapFormat::HeightFloat, false)
        .unwrap()
        .apply(&mut roundtrip)
        .unwrap();
    assert_eq!(roundtrip.sections[8], source.sections[8]);
    let bytes = encode(&source, MapFormat::Height).unwrap();
    let image = image::load_from_memory(&bytes).unwrap();
    assert_eq!(image.color(), image::ColorType::L16);
    let before = roundtrip.clone();
    decode(&bytes, MapFormat::Height, false)
        .unwrap()
        .apply(&mut roundtrip)
        .unwrap();
    for z in 0..HEIGHT_SIDE {
        for x in 0..HEIGHT_SIDE {
            assert!(
                (roundtrip.height(x, z) - source.height(x, z)).abs() <= 0.5 / 65535. + f32::EPSILON
            );
        }
    }
    for i in 0..roundtrip.sections.len() {
        if i != 8 {
            assert_eq!(roundtrip.sections[i], before.sections[i]);
        }
    }
    let saved = roundtrip.encode().unwrap();
    Document::decode(&saved).unwrap();
    crate::assets::track::Track::decode(&saved).unwrap();
}

#[test]
fn grayscale_bmp_maps_black_white_and_eight_bit_values_without_flipping() {
    let mut image = image::GrayImage::new(256, 256);
    image.put_pixel(7, 19, image::Luma([128]));
    image.put_pixel(255, 0, image::Luma([255]));
    let mut output = Cursor::new(Vec::new());
    DynamicImage::ImageLuma8(image)
        .write_to(&mut output, ImageFormat::Bmp)
        .unwrap();
    let mut document = fixture();
    decode(output.get_ref(), MapFormat::Height, false)
        .unwrap()
        .apply(&mut document)
        .unwrap();
    assert_eq!(document.height(0, 0), 0.);
    assert_eq!(document.height(255, 0), 1.);
    assert!((document.height(7, 19) - 128. / 255.).abs() < 1e-7);
    assert_eq!(document.height(19, 7), 0.);
}

#[test]
fn surface_matching_is_explicit_and_transparency_is_rejected() {
    let [r, g, b] = SURFACE_COLORS[2];
    let mut image = image::RgbaImage::from_pixel(2048, 2048, image::Rgba([r, g, b, 255]));
    image.put_pixel(17, 23, image::Rgba([r + 1, g, b, 255]));
    let bytes = png(DynamicImage::ImageRgba8(image.clone()));
    assert!(decode(&bytes, MapFormat::Surface, false).is_err());
    let map = decode(&bytes, MapFormat::Surface, true).unwrap();
    assert_eq!(map.mapped_pixels, 1);
    assert!(map.bytes.iter().all(|&v| v == 2));
    image.put_pixel(17, 23, image::Rgba([r, g, b, 0]));
    let bytes = png(DynamicImage::ImageRgba8(image));
    assert!(decode(&bytes, MapFormat::Surface, true).is_err());
}

#[test]
fn malformed_dimensions_colour_heights_and_invalid_floats_are_rejected() {
    let small = png(DynamicImage::ImageLuma8(image::GrayImage::new(255, 256)));
    assert!(decode(&small, MapFormat::Height, false).is_err());
    assert!(decode(&small[..small.len() / 2], MapFormat::Height, false).is_err());
    let color = png(DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        256,
        256,
        image::Rgb([1, 2, 3]),
    )));
    assert!(decode(&color, MapFormat::Height, false).is_err());
    let alpha = png(DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        256,
        256,
        image::Rgba([0, 0, 0, 254]),
    )));
    assert!(decode(&alpha, MapFormat::Height, false).is_err());
    let mut raw = vec![0; HEIGHT_SIDE * HEIGHT_SIDE * 4];
    for value in [f32::NAN, f32::INFINITY, -0.01, 1.01] {
        raw[..4].copy_from_slice(&value.to_le_bytes());
        assert!(decode(&raw, MapFormat::HeightFloat, false).is_err());
    }
    assert!(decode(&raw[1..], MapFormat::HeightFloat, false).is_err());
}

#[test]
fn export_preserves_track_and_existing_destination_on_failed_publish() {
    let root = std::env::temp_dir().join(crate::profiles::new_id());
    std::fs::create_dir(&root).unwrap();
    let path = root.join("height.f32");
    let document = fixture();
    let before = document.clone();
    export(&document, MapFormat::HeightFloat, &path, None).unwrap();
    let original = std::fs::read(&path).unwrap();
    assert!(export(&document, MapFormat::HeightFloat, &path, None).is_err());
    assert!(export(&document, MapFormat::HeightFloat, &path, Some(b"stale")).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert!(export(&document, MapFormat::Height, &path, Some(&original)).is_err());
    assert!(document.same_content(&before));
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn gr1_maps_use_gr1_sizes_ids_and_byte_heights() {
    let bytes =
        std::fs::read(Path::new(env!("GAME_ROOT")).join("assets/tracks/RR/kaward.trk")).unwrap();
    let source = Document::decode_trk(&bytes).unwrap();
    assert!(encode(&source, MapFormat::HeightFloat).is_err());
    let surface = encode(&source, MapFormat::Surface).unwrap();
    let heights = encode(&source, MapFormat::Height).unwrap();
    assert_eq!(
        image::load_from_memory(&surface).unwrap().dimensions(),
        (512, 512)
    );
    let height_image = image::load_from_memory(&heights).unwrap();
    assert_eq!(height_image.dimensions(), (64, 64));
    assert_eq!(height_image.color(), image::ColorType::L8);
    // GR2-sized maps and float heights are refused for a GR1 document.
    assert!(decode_for(&surface, MapFormat::Surface, false, false).is_err());
    assert!(decode_for(&[0; 64 * 64 * 4], MapFormat::HeightFloat, true, false).is_err());
    let gr2 = encode(&fixture(), MapFormat::Surface).unwrap();
    assert!(decode_for(&gr2, MapFormat::Surface, true, true).is_err());
    // A map read for one format does not apply to the other.
    let mut target = fixture();
    let map = decode_for(&heights, MapFormat::Height, true, false).unwrap();
    assert!(map.apply(&mut target).is_err());
    // Round trips leave the .trk byte-identical.
    let mut roundtrip = source.clone();
    for (format, bytes) in [
        (MapFormat::Surface, &surface),
        (MapFormat::Height, &heights),
    ] {
        decode_for(bytes, format, true, false)
            .unwrap()
            .apply(&mut roundtrip)
            .unwrap();
    }
    assert!(roundtrip.same_content(&source));
    assert_eq!(roundtrip.encode().unwrap(), bytes);
    // Nearest-colour matching never picks GR1's reserved IDs.
    let mut image = image::RgbImage::from_pixel(512, 512, image::Rgb(trk::SURFACE_COLORS[2]));
    image.put_pixel(3, 4, image::Rgb(trk::SURFACE_COLORS[14]));
    image.put_pixel(5, 6, image::Rgb([140, 113, 88]));
    let exact = png(DynamicImage::ImageRgb8(image));
    let map = decode_for(&exact, MapFormat::Surface, true, true).unwrap();
    assert_eq!(map.bytes[4 * 512 + 3], 14);
    assert!(map.bytes[6 * 512 + 5] < trk::PAINTABLE);
    assert_eq!(map.mapped_pixels, 1);
}
