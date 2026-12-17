use super::*;
use crate::track_editor::{Document, History, save_as};
use std::path::Path;

fn root() -> &'static Path {
    Path::new(env!("GAME_ROOT"))
}
fn with_record() -> Vec<u8> {
    let (mut bytes, _) = oval();
    let start = bytes.len() - TRAILER_BYTES;
    bytes[start..start + 2].copy_from_slice(&1234u16.to_le_bytes());
    bytes[start + 14..start + 20].copy_from_slice(b"Driver");
    bytes
}
fn oval() -> (Vec<u8>, Trk) {
    let bytes = std::fs::read(root().join("fixtures/oval.trk")).unwrap();
    let document = Trk::decode(&bytes).unwrap();
    (bytes, document)
}
fn clean_trailer() -> Vec<u8> {
    let mut trailer = vec![0; TRAILER_BYTES];
    for slot in 0..7 {
        trailer[slot * 2..slot * 2 + 2].copy_from_slice(&6000u16.to_le_bytes());
    }
    trailer
}
/// The first scenery item of the Objects layer.
fn first_scenery(document: &Trk) -> usize {
    (0..document.count(Layer::Objects))
        .find(|&i| document.record(Layer::Objects, i).kind != PIT_CREW)
        .unwrap()
}

#[test]
fn unchanged_oval_preserves_main_data_and_empty_records() {
    let (bytes, mut document) = oval();
    let track = Track::decode(&bytes).unwrap();
    assert_eq!(track.version, 0x120);
    assert_eq!(document.main_data().unwrap(), bytes[..track.main_end]);
    assert!(track.records().slots.iter().all(Option::is_none));
    assert_eq!(bytes[track.main_end..], clean_trailer());
    assert_eq!(document.encode().unwrap(), bytes);

    let original = document.clone();
    document.set_author(&original.author()).unwrap();
    document.set_description(&original.description()).unwrap();
    document.set_properties(original.properties());
    assert!(document.same_content(&original));
    assert_eq!(document.encode().unwrap(), bytes);
}

#[test]
fn an_edit_writes_1_20_and_drops_the_stored_records() {
    let bytes = with_record();
    let mut document = Trk::decode(&bytes).unwrap();
    let source = Track::decode(&bytes).unwrap();
    assert!(
        source.records().slots.iter().any(Option::is_some),
        "the fixture should carry lap records"
    );
    let index = first_scenery(&document);
    let mut record = document.record(Layer::Objects, index);
    record.values[0] += 1.;
    document.put_record(Layer::Objects, index, &record).unwrap();
    let saved = document.encode().unwrap();
    let track = Track::decode(&saved).unwrap();
    assert_eq!(track.version, 0x120);
    assert_eq!(saved[..2], 0x120u16.to_le_bytes());
    assert_eq!(saved[track.main_end..], clean_trailer());
    assert!(track.records().available);
    assert!(track.records().slots.iter().all(Option::is_none));
    assert_ne!(track.course_sha256(), source.course_sha256());
    // Everything but the moved object reads back unchanged.
    assert_eq!(track.land, source.land);
    assert_eq!(track.heights, source.heights);
    assert_eq!(track.checkpoints, source.checkpoints);
    assert_eq!(track.ai_line, source.ai_line);
    assert_eq!(track.ai_track_length(), source.ai_track_length());
    assert_eq!(track.author, source.author);
    assert_eq!(track.description, source.description);
    let changed: Vec<_> = (0..track.objects.len())
        .filter(|&i| {
            let (a, b) = (&track.objects[i], &source.objects[i]);
            (a.kind, a.auxiliary, a.x, a.z, a.angle) != (b.kind, b.auxiliary, b.x, b.z, b.angle)
        })
        .collect();
    assert_eq!(changed.len(), 1);
    let reopened = Trk::decode(&saved).unwrap();
    assert!(reopened.same_content(&document));
    assert_eq!(reopened.encode().unwrap(), saved);
}

#[test]
fn text_and_camera_edits_keep_the_stored_records() {
    let bytes = with_record();
    let source = Track::decode(&bytes).unwrap();
    let mut document = Trk::decode(&bytes).unwrap();
    document.set_author("Someone else").unwrap();
    let mut properties = document.properties();
    properties.rotation += 10;
    properties.zoom += 5;
    properties.finish_line ^= 1;
    document.set_properties(properties);
    let saved = document.encode().unwrap();
    let track = Track::decode(&saved).unwrap();
    assert_eq!(track.version, 0x120);
    assert_eq!(track.author, "Someone else");
    assert_eq!(saved[track.main_end..], bytes[source.main_end..]);
    assert_eq!(track.records().slots, source.records().slots);
    // Water changes what cars drive through, so the records go.
    properties.water += 1;
    document.set_properties(properties);
    let saved = document.encode().unwrap();
    let track = Track::decode(&saved).unwrap();
    assert_eq!(saved[track.main_end..], clean_trailer());
}

#[test]
fn older_versions_save_their_course_as_1_20() {
    {
        let bytes = crate::track_editor::gr1::tests::legacy_bytes(0x103);
        let source = Track::decode(&bytes).unwrap();
        assert_eq!(source.version, 0x103);
        let mut document = Trk::decode(&bytes).unwrap();
        let mut start = document.record(Layer::Starts, 0);
        start.values[2] = (start.values[2] + 15.) % 360.;
        document.put_record(Layer::Starts, 0, &start).unwrap();
        let track = Track::decode(&document.encode().unwrap()).unwrap();
        assert_eq!(track.version, 0x120);
        assert_eq!(
            (track.size, track.water, track.view_angle, track.rotation),
            (
                source.size,
                source.water,
                source.view_angle,
                source.rotation
            )
        );
        // 1.03 has no zoom or finish bytes; the decoded defaults are written out.
        assert_eq!(
            (track.zoom, track.finish_line),
            (source.zoom, source.finish_line)
        );
        assert_eq!(track.land, source.land);
        assert_eq!(track.heights, source.heights);
        assert_eq!(track.pits, source.pits);
        assert_eq!(track.checkpoints, source.checkpoints);
        assert_eq!(track.ai_line, source.ai_line);
        assert_eq!(track.pit_line, source.pit_line);
        assert_eq!(track.author, source.author);
        assert_eq!(track.description, source.description);
        assert_eq!(track.ai_track_length(), source.ai_track_length());
        assert_eq!(track.objects.len(), source.objects.len());
        assert_ne!(track.objects[0].angle, source.objects[0].angle);
        assert_eq!(track.objects[1..].len(), source.objects[1..].len());
    }
    // Headerless files keep their metadata through the 1.20 rewrite.
    let bytes = crate::track_editor::gr1::tests::legacy_bytes(0);
    let mut document = Trk::decode(&bytes).unwrap();
    document.set_description("Line one\nLine two").unwrap();
    let track = Track::decode(&document.encode().unwrap()).unwrap();
    assert_eq!(track.version, 0x120);
    assert_eq!(track.author, "René");
    assert_eq!(track.description, "Line one\r\nLine two");
    assert_eq!(track.ai_line, [[1, 2], [3, 4]]);
}

#[test]
fn headings_and_positions_round_trip_every_stored_raw_value() {
    let (_, document) = oval();
    let c = &document.content;
    let poses = c
        .starts
        .iter()
        .map(|s| [s.x, s.z, s.angle])
        .chain(c.objects.iter().map(|o| o.pose()));
    for [x, z, a] in poses {
        assert_eq!(angle(heading(a)).unwrap(), a % ANGLE_TURN as u16);
        if x <= 1024 && z <= 1024 {
            assert_eq!(document.raw(document.world(x)).unwrap(), x);
            assert_eq!(document.raw(document.world(z)).unwrap(), z);
        }
    }
    // Starts face the way their cars do: a raw angle of zero points along +X.
    assert_eq!(heading(0), 90.);
    assert_eq!(angle(90.).unwrap(), 0);
    assert_eq!(angle(0.).unwrap(), 47124);
}

#[test]
fn editing_one_field_keeps_the_others_raw_values() {
    let (_, mut document) = oval();
    let index = first_scenery(&document);
    let before = document.content.objects[index];
    let mut record = document.record(Layer::Objects, index);
    record.values[1] += 3.3;
    document.put_record(Layer::Objects, index, &record).unwrap();
    let (Item::Scenery(a), Item::Scenery(b)) = (before, document.content.objects[index]) else {
        panic!("scenery became a pit crew");
    };
    assert_eq!(
        (a.kind, a.auxiliary, a.x, a.angle),
        (b.kind, b.auxiliary, b.x, b.angle)
    );
    assert_ne!(a.z, b.z);
    // Putting back an unchanged record is a no-op.
    let mut copy = document.clone();
    copy.put_record(Layer::Objects, index, &copy.record(Layer::Objects, index))
        .unwrap();
    assert!(copy.same_content(&document));
    // A new position snaps to the 1/1024 grid of the world size.
    let step = document.size() / 1024.;
    let snapped = document.record(Layer::Objects, index).values[1];
    assert!(((snapped / step) - (snapped / step).round()).abs() < 1e-4);
}

#[test]
fn gates_move_rigidly_and_rebuild_from_heading_and_width() {
    let (_, mut document) = oval();
    let before = document.content.checkpoints[0];
    let mut gate = document.record(Layer::Checkpoints, 0);
    let step = document.size() / 1024.;
    gate.values[0] += step * 5.;
    gate.values[1] -= step * 2.;
    document.put_record(Layer::Checkpoints, 0, &gate).unwrap();
    let after = document.content.checkpoints[0];
    assert_eq!(
        after,
        [before[0] + 5, before[1] - 2, before[2] + 5, before[3] - 2]
    );
    let mut gate = document.record(Layer::Checkpoints, 0);
    gate.values[3] = 10.;
    gate.values[2] = 90.;
    document.put_record(Layer::Checkpoints, 0, &gate).unwrap();
    let [x0, z0, x1, z1] = document.content.checkpoints[0];
    assert_eq!(z0, z1, "a 90° gate runs along X");
    assert!((f32::from(x1 - x0) * step - 10.).abs() <= step);
    gate.values[3] = 0.;
    assert!(document.put_record(Layer::Checkpoints, 0, &gate).is_err());
    // Limiter gates use the same record shape.
    let count = document.count(Layer::Limiters);
    let limiter = Record {
        kind: 0,
        style: 0,
        values: vec![50., 50., 0., 8.],
    };
    document
        .put_record(Layer::Limiters, count, &limiter)
        .unwrap();
    let track = document.game_track().unwrap();
    assert_eq!(track.limiters.len(), count + 1);
    let [x0, z0, x1, z1] = track.limiters[count];
    assert_eq!(x0, x1, "a 0° gate runs along Z");
    assert!(z1 > z0);
}

#[test]
fn objects_are_gr1_kinds_and_at_most_six_pit_crews() {
    let (_, mut document) = oval();
    let place = |document: &mut Trk, kind| {
        let index = document.count(Layer::Objects);
        document.put_record(
            Layer::Objects,
            index,
            &Record {
                kind,
                style: 0,
                values: vec![20., 20., 45.],
            },
        )
    };
    for kind in [33, 37, 80] {
        assert!(place(&mut document, kind).is_err(), "kind {kind}");
    }
    assert!(
        document
            .put_record(
                Layer::Objects,
                document.count(Layer::Objects),
                &Record {
                    kind: 5,
                    style: 1,
                    values: vec![20., 20., 0.],
                },
            )
            .is_err()
    );
    for kind in object_kinds().filter(|&k| k != PIT_CREW) {
        place(&mut document, kind).unwrap();
    }
    while document.pit_count() < PIT_LIMIT {
        place(&mut document, PIT_CREW).unwrap();
    }
    assert!(place(&mut document, PIT_CREW).is_err());
    let track = Track::decode(&document.encode().unwrap()).unwrap();
    track.validate_handling().unwrap();
    assert_eq!(track.pits.len(), PIT_LIMIT);
    // Turning a crew into scenery frees its place.
    let crew = (0..document.count(Layer::Objects))
        .find(|&i| document.record(Layer::Objects, i).kind == PIT_CREW)
        .unwrap();
    let mut record = document.record(Layer::Objects, crew);
    record.kind = 4;
    document.put_record(Layer::Objects, crew, &record).unwrap();
    place(&mut document, PIT_CREW).unwrap();
}

#[test]
fn starts_stay_six_and_line_nodes_are_points() {
    let (_, mut document) = oval();
    assert_eq!(document.count(Layer::Starts), 6);
    assert!(document.delete_record(Layer::Starts, 0).is_err());
    let start = document.record(Layer::Starts, 0);
    assert!(document.put_record(Layer::Starts, 6, &start).is_err());
    let node = document.record(Layer::Racing, 0);
    assert_eq!(node.values.len(), 2);
    let mut heading = node.clone();
    heading.values.push(0.);
    assert!(document.put_record(Layer::Racing, 0, &heading).is_err());
    let count = document.count(Layer::Racing);
    document.set_first_ai_node(3).unwrap();
    assert_eq!(document.count(Layer::Racing), count);
    assert_eq!(
        document.record(Layer::Racing, count - 3).values,
        node.values
    );
}

#[test]
fn lap_length_follows_the_ai_line_and_size() {
    let (bytes, mut document) = oval();
    let cached = Track::decode(&bytes).unwrap().ai_track_length();
    document.set_author("Someone else").unwrap();
    let track = Track::decode(&document.encode().unwrap()).unwrap();
    assert_eq!(track.ai_track_length(), cached);
    let mut node = document.record(Layer::Racing, 0);
    node.values[0] += 10.;
    document.put_record(Layer::Racing, 0, &node).unwrap();
    let track = Track::decode(&document.encode().unwrap()).unwrap();
    assert_eq!(
        track.ai_track_length(),
        calculated_lap_length_meters(&track.ai_line, track.size)
    );
    document.set_world_size(200).unwrap();
    let resized = Track::decode(&document.encode().unwrap()).unwrap();
    assert_eq!(resized.ai_line, track.ai_line);
    assert_eq!(
        resized.ai_track_length(),
        calculated_lap_length_meters(&resized.ai_line, 200)
    );
}

#[test]
fn text_is_cp1252_within_the_stored_fields() {
    let (_, mut document) = oval();
    document.set_author("Ärjä Öljy").unwrap();
    assert_eq!(document.author(), "Ärjä Öljy");
    assert!(document.set_author(&"x".repeat(30)).is_err());
    document.set_author(&"x".repeat(29)).unwrap();
    assert!(document.set_author("雪").is_err());
    assert!(document.set_description(&"y".repeat(500)).is_err());
    document.set_description("First\r\nSecond\nThird").unwrap();
    assert_eq!(document.description(), "First\nSecond\nThird");
    let track = Track::decode(&document.encode().unwrap()).unwrap();
    assert_eq!(track.author, "x".repeat(29));
    assert_eq!(track.description, "First\r\nSecond\r\nThird");
}

#[test]
fn terrain_edits_stay_whole_bytes_and_paintable_ids() {
    let (_, mut document) = oval();
    let size = document.size();
    let middle = [size * 0.5, size * 0.5];
    // Reserved IDs stay where the file has them, never painted.
    assert!(
        Document::from(document.clone())
            .brush(middle, middle, 2., Brush::Surface(PAINTABLE))
            .is_err()
    );
    document.brush(middle, middle, 2., Brush::Surface(12));
    assert_eq!(document.surface(SURFACE_SIDE / 2, SURFACE_SIDE / 2), 12);
    document.brush(middle, middle, size * 0.1, Brush::Height(0.5));
    assert_eq!(
        document.heights()[HEIGHT_SIDE / 2 * HEIGHT_SIDE + HEIGHT_SIDE / 2],
        128
    );
    let before = document.heights().to_vec();
    document.brush(middle, middle, size * 0.1, Brush::Raise(0.02));
    let raised = document.heights()[HEIGHT_SIDE / 2 * HEIGHT_SIDE + HEIGHT_SIDE / 2];
    assert_eq!(raised, 133);
    assert!(
        document
            .heights()
            .iter()
            .zip(&before)
            .all(|(after, before)| after >= before)
    );
    document.flatten(1.);
    assert!(document.heights().iter().all(|&h| h == 255));
    let track = Track::decode(&document.encode().unwrap()).unwrap();
    assert_eq!(
        track.land[SURFACE_SIDE / 2 * SURFACE_SIDE + SURFACE_SIDE / 2],
        12
    );
    assert!(track.heights.iter().all(|&h| h == 255));
}

#[test]
fn preview_places_gr1_scenery_from_the_objects_layer() {
    let (_, document) = oval();
    let palette = crate::assets::visual::Palette::load(
        root().join("assets/palettes/RR/ReverseRally.pal").to_str(),
        &[],
    )
    .unwrap();
    let snapshot = document.preview(&palette).unwrap();
    assert_eq!(snapshot.rgba.len(), SURFACE_SIDE * SURFACE_SIDE * 4);
    assert_eq!(snapshot.objects.len(), snapshot.object_indices.len());
    assert!(!snapshot.objects.is_empty());
    for &index in &snapshot.object_indices {
        let kind = document.record(Layer::Objects, index).kind;
        assert!(placeable(kind) && kind != 31, "kind {kind}");
    }
    let game = document.game_track().unwrap();
    let rendered = game.objects[GRID..]
        .iter()
        .filter(|o| placeable(o.kind) && o.kind != 31)
        .count();
    assert_eq!(snapshot.objects.len(), rendered);
    for kind in object_kinds() {
        let geometry = catalogue_geometry(kind).unwrap();
        assert_eq!(
            geometry.is_empty(),
            matches!(kind, PIT_CREW | 31),
            "kind {kind}"
        );
    }
}

#[test]
fn documents_save_gr1_tracks_as_trk_files() {
    let (bytes, document) = oval();
    let document = Document::from(document);
    assert!(document.is_gr1());
    assert_eq!(document.extension(), "trk");
    assert_eq!(document.fields(Layer::Racing), 2);
    assert!(document.defaults().use_gr1_objects);
    assert!(document.clone().set_defaults(Default::default()).is_err());
    assert!(document.clone().set_text(0, "Name").is_err());
    let directory = std::env::temp_dir().join(crate::profiles::new_id());
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("Copy.trk");
    assert!(save_as(&document, &directory.join("Copy.track"), None).is_err());
    assert_eq!(save_as(&document, &path, None).unwrap(), bytes);
    let mut history = History::new(Document::decode_trk(&std::fs::read(&path).unwrap()).unwrap());
    let before = history.document.clone();
    history.document.set_text(1, "Edited").unwrap();
    history.commit(before);
    assert!(history.dirty());
    let saved = save_as(&history.document, &path, Some(&bytes)).unwrap();
    assert_eq!(
        Document::decode_trk(&std::fs::read(&path).unwrap())
            .unwrap()
            .text(1),
        "Edited"
    );
    assert_eq!(std::fs::read(&path).unwrap(), saved);
    // A changed destination is refused and kept.
    assert!(save_as(&history.document, &path, Some(&bytes)).is_err());
    std::fs::remove_dir_all(directory).unwrap();
}
