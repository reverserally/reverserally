use super::*;

#[test]
fn gr1_object_mode_round_trips_changes_course_identity_and_preview_without_rewriting_records() {
    let original = fixture();
    let mut doc = original.clone();
    doc.put_record(
        Layer::Objects,
        doc.count(Layer::Objects),
        &Record {
            kind: 73,
            style: 0,
            values: vec![20., 20., 90.],
        },
    )
    .unwrap();
    let before = doc.clone();
    let bytes = before.encode().unwrap();
    let native = crate::assets::track::Track::decode(&bytes).unwrap();
    let properties = Defaults {
        use_gr1_objects: true,
        ..doc.defaults()
    };
    doc.set_defaults(properties).unwrap();
    assert_eq!(doc.sections[1..], before.sections[1..]);
    assert!(!doc.same_preview(&before));
    let reopened = Document::decode(&doc.encode().unwrap()).unwrap();
    assert!(reopened.defaults().use_gr1_objects);
    let classic = crate::assets::track::Track::decode(&reopened.encode().unwrap()).unwrap();
    assert_ne!(classic.course_sha256(), native.course_sha256());
    assert_eq!(classic.objects.last().unwrap().kind, 11);
    assert_eq!(native.objects.last().unwrap().kind, 201);
    let palette = crate::assets::visual::Palette::load(
        Some(concat!(
            env!("GAME_ROOT"),
            "/assets/palettes/RR/ReverseRally.pal"
        )),
        &[],
    )
    .unwrap();
    let snapshot = reopened.preview(&palette).unwrap();
    assert_eq!(snapshot.objects.last().unwrap().kind, 11);
    let mut weather = reopened.clone();
    weather
        .set_defaults(Defaults {
            default_weather: Some(crate::weather::Atmosphere::Foggy),
            ..properties
        })
        .unwrap();
    assert!(weather.same_preview(&reopened));
    assert_eq!(
        crate::assets::track::Track::decode(&weather.encode().unwrap())
            .unwrap()
            .course_sha256(),
        classic.course_sha256()
    );
    doc.set_defaults(before.defaults()).unwrap();
    assert_eq!(doc.encode().unwrap(), bytes);
}

#[test]
fn height_view_normalizes_to_percentiles_clamps_outliers_and_preserves_native_axes() {
    let mut document = Document::create(&NewTrack::default()).unwrap();
    let samples: Vec<u8> = (0..HEIGHT_SIDE * HEIGHT_SIDE)
        .flat_map(|i| {
            let height: f32 = match i {
                0..=655 => 0.,
                656..=32767 => 0.2,
                32768..=64879 => 0.6,
                _ => 1.,
            };
            height.to_le_bytes()
        })
        .collect();
    document.sections[8] = Arc::new(samples);
    for (x, z, height) in [(0, 0, 0.), (128, 0, 0.2), (255, 0, 0.4), (0, 255, 0.6)] {
        Arc::make_mut(&mut document.sections[8])[(z * HEIGHT_SIDE + x) * 4..][..4]
            .copy_from_slice(&f32::to_le_bytes(height));
    }
    let before = document.encode().unwrap();
    let range = document.height_range();
    assert_eq!([range.low, range.high], [0.2, 0.6]);
    assert_eq!(height_color(range.normalize(1.)), [255, 0, 0]);
    let rgb = document.rgb(HEIGHT_SIDE, true);
    for (x, z, color) in [
        (0, 0, [0, 255, 0]),
        (128, 0, [0, 255, 0]),
        (255, 0, [255, 255, 0]),
        (0, 255, [255, 0, 0]),
    ] {
        assert_eq!(&rgb[(z * HEIGHT_SIDE + x) * 3..][..3], &color);
    }
    assert_eq!(height_color(0.75), [255, 128, 0]);
    assert_eq!(before, document.encode().unwrap());
}

#[test]
fn height_range_interpolates_and_updates_with_import_flatten_undo_redo() {
    let before = Document::create(&NewTrack::default()).unwrap();
    let mut history = History::new(before.clone());
    let samples: Vec<u8> = (0..HEIGHT_SIDE * HEIGHT_SIDE)
        .flat_map(|i| (i as f32 / (HEIGHT_SIDE * HEIGHT_SIDE - 1) as f32).to_le_bytes())
        .collect();
    maps::decode(&samples, maps::MapFormat::HeightFloat, false)
        .unwrap()
        .apply(&mut history.document)
        .unwrap();
    history.commit(before.clone());
    let range = history.document.height_range();
    assert!((range.low - 0.02).abs() < 1e-7);
    assert!((range.high - 0.98).abs() < 1e-7);
    let imported = history.document.clone();
    history.document.flatten(0.45).unwrap();
    history.commit(imported);
    for (redo, expected) in [
        (None, 0.45),
        (Some(false), 0.02),
        (Some(false), 0.35),
        (Some(true), 0.02),
        (Some(true), 0.45),
    ] {
        if let Some(redo) = redo {
            if redo {
                history.redo();
            } else {
                history.undo();
            }
        }
        let range = history.document.height_range();
        assert!((range.low - expected).abs() < 1e-7);
        if range.low == range.high {
            assert_eq!(range.normalize(range.low), 0.5);
            assert!(
                history
                    .document
                    .rgb(2, true)
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .all(|c| *c == [255, 255, 0])
            );
        }
    }
}

#[test]
fn limiter_polygon_edits_round_trip_preserve_other_sections_and_restore_with_undo() {
    let before = Document::create(&NewTrack::default()).unwrap();
    let mut history = History::new(before.clone());
    let polygons = vec![
        vec![
            [10., 10.],
            [40., 10.],
            [40., 20.],
            [20., 20.],
            [20., 40.],
            [10., 40.],
        ],
        vec![[50., 50.], [50., 70.], [70., 70.], [70., 50.]],
    ];
    history.document.set_polygons(&polygons).unwrap();
    history.commit(before.clone());
    let bytes = history.document.encode().unwrap();
    let reopened = Document::decode(&bytes).unwrap();
    assert_eq!(reopened.polygons().unwrap(), polygons);
    for section in [0, 1, 2, 3, 5, 6, 7, 8] {
        assert_eq!(reopened.sections[section], before.sections[section]);
    }
    let track = crate::assets::gr2::decode(&bytes).unwrap();
    let areas = track.gr2.unwrap().limiter_polygons;
    assert!(crate::pit_limits::active(&areas, [15., 15.], [15., 15.]));
    assert!(!crate::pit_limits::active(&areas, [30., 30.], [30., 30.]));
    assert!(crate::pit_limits::active(&areas, [60., 60.], [60., 60.]));
    history.undo();
    assert!(history.document.same_content(&before));
    assert!(!history.dirty());
    history.redo();
    assert_eq!(history.document.polygons().unwrap(), polygons);
    history.document.set_polygons(&[]).unwrap();
    assert!(history.document.polygons().unwrap().is_empty());
}

#[test]
fn limiter_polygon_invalid_geometry_and_counts_are_atomic() {
    let mut document = fixture();
    let before = document.clone();
    let triangle = vec![[0., 0.], [20., 0.], [20., 20.]];
    for polygons in [
        vec![triangle.clone(); 256],
        vec![vec![[0., 0.]; 256]],
        vec![vec![[0., 0.]; 2]],
        vec![vec![[0., 0.], [0., 0.], [20., 20.]]],
        vec![vec![[0., 0.], [10., 10.], [20., 20.]]],
        vec![vec![[0., 0.], [20., 20.], [0., 20.], [20., 0.]]],
        vec![vec![[f32::NAN, 0.], [20., 0.], [20., 20.]]],
    ] {
        assert!(document.set_polygons(&polygons).is_err());
        assert!(document.same_content(&before));
    }
    document.set_polygons(&vec![triangle; 255]).unwrap();
    assert_eq!(document.polygons().unwrap().len(), 255);
    let vertices: Vec<_> = (0..255)
        .map(|i| {
            let angle = i as f32 / 255. * std::f32::consts::TAU;
            [50. + angle.cos() * 20., 50. + angle.sin() * 20.]
        })
        .collect();
    document.set_polygons(&[vertices]).unwrap();
    assert_eq!(document.polygons().unwrap()[0].len(), 255);
}

#[test]
fn extended_properties_round_trip_without_touching_unrelated_metadata() {
    let before = fixture();
    let mut d = before.clone();
    d.set_rotation(300).unwrap(); // Exercises both bytes of the native u16.
    d.set_property(5, 87).unwrap();
    d.set_real_world(true).unwrap();
    for (track_type, _) in TRACK_TYPES {
        d.set_track_type(track_type).unwrap();
        let reopened = Document::decode(&d.encode().unwrap()).unwrap();
        assert_eq!(reopened.rotation(), 300);
        assert_eq!(reopened.property(5), 87);
        assert!(reopened.real_world());
        assert_eq!(reopened.track_type(), track_type);
    }
    let tail = d.sections[0].len() - 14;
    assert_eq!(&d.sections[0][tail + 5..], &before.sections[0][tail + 5..]);
    d.set_text(0, "A much longer track name 🏁").unwrap();
    d.set_text(1, "Author").unwrap();
    d.set_text(2, "Description").unwrap();
    assert!(d.real_world());
    assert_eq!(d.track_type(), 0);
    d.set_real_world(false).unwrap();
    assert!(!d.real_world());
    let snapshot = d.clone();
    assert!(d.set_rotation(361).is_err());
    assert!(d.set_track_type(7).is_err());
    assert!(d.set_property(6, 0).is_err());
    assert!(d.same_content(&snapshot));
}

#[test]
fn native_track_type_values_and_real_world_samples_match_original_editor() {
    assert_eq!(
        TRACK_TYPES,
        [
            (1, "Circuit"),
            (6, "StreetCircuit"),
            (2, "RoadCourse"),
            (3, "Oval"),
            (4, "Stunt"),
            (5, "OffRoad"),
            (0, "Other"),
        ]
    );
}

#[test]
fn world_resize_scales_all_course_geometry_and_undo_restores_exact_bytes() {
    let before = fixture();
    let mut h = History::new(before.clone());
    h.document.set_world_size(128).unwrap();
    let scale = 128. / before.size();
    for layer in [
        Layer::Starts,
        Layer::Objects,
        Layer::Checkpoints,
        Layer::Racing,
        Layer::PitRoute,
    ] {
        for i in 0..before.count(layer) {
            let a = before.record(layer, i);
            let b = h.document.record(layer, i);
            assert_eq!((a.kind, a.style), (b.kind, b.style));
            for field in 0..a.values.len() {
                if field == 2 {
                    assert_eq!(a.values[field].to_bits(), b.values[field].to_bits());
                } else {
                    assert_eq!(b.values[field], a.values[field] * scale);
                }
            }
        }
    }
    for (a, b) in before
        .polygons()
        .unwrap()
        .iter()
        .zip(h.document.polygons().unwrap())
    {
        for (a, b) in a.iter().zip(b) {
            assert_eq!(b, a.map(|coordinate| coordinate * scale));
        }
    }
    assert_eq!(before.sections[7], h.document.sections[7]);
    assert_eq!(before.sections[8], h.document.sections[8]);
    let resized = h.document.clone();
    h.commit(before.clone());
    let reopened = Document::decode(&resized.encode().unwrap()).unwrap();
    // Resizing regenerates the thumbnail on save; authored data remains exact.
    assert_eq!(resized.sections[..9], reopened.sections[..9]);
    h.undo();
    assert!(h.document.same_content(&before));
    assert!(!h.dirty());
    h.redo();
    assert!(h.document.same_content(&resized));
    let snapshot = h.document.clone();
    assert!(h.document.set_world_size(0).is_err());
    assert!(h.document.same_content(&snapshot));
    h.document.set_world_size(1).unwrap();
    h.document.set_world_size(255).unwrap();
    h.document.validate().unwrap();
}

#[test]
fn track_defaults_preserve_standard_sections_course_identity_and_no_op_bytes() {
    use crate::{lighting::StartTime, weather::Atmosphere};
    let original = fixture();
    let baseline = original.encode().unwrap();
    let defaults = Defaults {
        use_gr1_objects: false,
        default_time_of_day: Some(StartTime::EVENING),
        default_weather: Some(Atmosphere::Foggy),
        rain_probability: Some(crate::assets::gr2::conditions::RainProbability::High),
    };
    let mut doc = original.clone();
    doc.set_defaults(defaults).unwrap();
    assert_eq!(
        &doc.sections[0][..original.sections[0].len()],
        original.sections[0].as_slice()
    );
    assert_eq!(doc.sections[1..], original.sections[1..]);
    assert!(doc.same_preview(&original));
    let bytes = doc.encode().unwrap();
    assert_eq!(
        bytes.len(),
        baseline.len() + defaults.encode().unwrap().len()
    );
    let reopened = Document::decode(&bytes).unwrap();
    assert_eq!(reopened.defaults(), defaults);
    assert_eq!(reopened.encode().unwrap(), bytes);
    let before = crate::assets::track::Track::decode(&baseline).unwrap();
    let after = crate::assets::track::Track::decode(&bytes).unwrap();
    assert_eq!(after.gr2.as_ref().unwrap().defaults, defaults);
    assert_eq!(before.course_sha256(), after.course_sha256());
    doc.set_text(2, "Updated description").unwrap();
    assert_eq!(doc.defaults(), defaults);
    doc.brush([20., 20.], [20., 20.], 1., Brush::Surface(1))
        .unwrap();
    let edited = Document::decode(&doc.encode().unwrap()).unwrap();
    assert_eq!(edited.defaults(), defaults);
    assert_ne!(edited.sections[9], reopened.sections[9]);
    let mut restored = reopened;
    restored.set_defaults(Defaults::default()).unwrap();
    assert_eq!(restored.encode().unwrap(), baseline);
}

#[test]
fn track_defaults_survive_native_metadata_edits_resize_and_clearing() {
    let mut document = fixture();
    let tail = strings(&document.sections[0]).unwrap()[2].end;
    let opaque_tail = document.sections[0][tail + 5..tail + 14].to_vec();
    let defaults = Defaults {
        use_gr1_objects: false,
        default_time_of_day: Some(crate::lighting::StartTime::from_minutes(1127).unwrap()),
        default_weather: Some(crate::weather::Atmosphere::Foggy),
        rain_probability: Some(RainProbability::High),
    };
    document.set_defaults(defaults).unwrap();
    // Every track type round-trips in
    // extended_properties_round_trip_without_touching_unrelated_metadata.
    let track_type = 6;
    document.set_track_type(track_type).unwrap();
    document.set_real_world(true).unwrap();
    document
        .set_text(2, "Changed description shifts native metadata and defaults")
        .unwrap();
    let reopened = Document::decode(&document.encode().unwrap()).unwrap();
    assert_eq!(reopened.track_type(), track_type);
    assert!(reopened.real_world());
    assert_eq!(reopened.defaults(), defaults);
    let tail = strings(&reopened.sections[0]).unwrap()[2].end;
    assert_eq!(&reopened.sections[0][tail + 5..tail + 14], opaque_tail);
    assert_eq!(
        &reopened.sections[0][tail + 14..],
        defaults.encode().unwrap()
    );
    document.set_world_size(128).unwrap();
    document.set_real_world(false).unwrap();
    assert_eq!(document.defaults(), defaults);
    document.set_defaults(Defaults::default()).unwrap();
    let reopened = Document::decode(&document.encode().unwrap()).unwrap();
    assert_eq!(reopened.defaults(), Defaults::default());
    assert_eq!(reopened.track_type(), track_type);
    assert!(!reopened.real_world());
    assert_eq!(reopened.size(), 128.);
}

#[test]
fn track_defaults_history_handles_partial_values_and_clearing() {
    let mut history = History::new(fixture());
    let original = history.document.clone();
    let defaults = Defaults {
        use_gr1_objects: false,
        default_time_of_day: Some(crate::lighting::StartTime::NIGHT),
        default_weather: None,
        rain_probability: None,
    };
    history.document.set_defaults(defaults).unwrap();
    history.commit(original.clone());
    assert!(history.dirty());
    history.undo();
    assert!(!history.dirty());
    assert_eq!(history.document.defaults(), Defaults::default());
    history.redo();
    assert_eq!(history.document.defaults(), defaults);
    let saved = history.document.encode().unwrap();
    let document = Document::decode(&saved).unwrap();
    assert_eq!(document.defaults(), defaults);
    let mut invalid = original.clone();
    Arc::make_mut(&mut invalid.sections[0]).extend(b"not an RR extension");
    assert!(Document::decode(&assemble(&invalid.sections)).is_err());
    assert!(crate::assets::track::Track::decode(&assemble(&invalid.sections)).is_err());
}

#[test]
fn new_track_round_trips_without_a_source_and_has_empty_course_layers() {
    for size in [1, 255] {
        let options = NewTrack {
            size,
            name: "Uusi rata 🏁".into(),
            author: "Test author".into(),
            surface: 13,
            height: 0.6234567,
        };
        let doc = Document::create(&options).unwrap();
        assert_eq!(doc.size(), f32::from(size));
        assert_eq!(doc.text(0), options.name);
        assert_eq!(doc.text(1), options.author);
        assert_eq!(doc.text(2), "");
        assert!(doc.sections[7].iter().all(|&id| id == 13));
        assert!(
            doc.sections[8]
                .as_chunks::<4>()
                .0
                .iter()
                .all(|b| f32::from_le_bytes(*b) == options.height)
        );
        assert_eq!(doc.count(Layer::Starts), 8);
        for layer in [
            Layer::Objects,
            Layer::Checkpoints,
            Layer::Racing,
            Layer::PitRoute,
        ] {
            assert_eq!(doc.count(layer), 0);
        }
        assert!(doc.polygons().unwrap().is_empty());
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("New.track");
        let bytes = save_as(&doc, &path, None).unwrap();
        let reopened = Document::open(&path).unwrap();
        assert!(doc.same_content(&reopened));
        assert_eq!(reopened.encode().unwrap(), bytes);
        let track = crate::assets::track::Track::decode(&bytes).unwrap();
        assert_eq!(track.gr2.unwrap().grid_slots, 8);
        let preview = doc.preview(&preview_palette()).unwrap();
        assert!(preview.objects.is_empty());
        assert_eq!(preview.terrain.world_size, f32::from(size));
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }
}

#[test]
fn new_track_rejects_invalid_options_and_remains_unsaved_after_undo() {
    let valid = NewTrack::default();
    for options in [
        NewTrack {
            size: 0,
            ..valid.clone()
        },
        NewTrack {
            surface: 14,
            ..valid.clone()
        },
        NewTrack {
            height: f32::NAN,
            ..valid.clone()
        },
        NewTrack {
            height: f32::INFINITY,
            ..valid.clone()
        },
        NewTrack {
            height: -0.1,
            ..valid.clone()
        },
        NewTrack {
            height: 1.1,
            ..valid.clone()
        },
        NewTrack {
            name: "  ".into(),
            ..valid.clone()
        },
        NewTrack {
            author: "x".repeat(65537),
            ..valid.clone()
        },
    ] {
        assert!(Document::create(&options).is_err());
    }
    let mut history = History::unsaved(Document::create(&valid).unwrap());
    let before = history.document.clone();
    history.document.set_text(0, "Changed").unwrap();
    history.commit(before.clone());
    history.undo();
    assert!(history.document.same_content(&before));
    assert!(history.dirty());
    history.mark_saved();
    assert!(!history.dirty());
    history.redo();
    assert!(history.dirty());
    history.undo();
    assert!(!history.dirty());
}

#[test]
fn snapping_rounds_wraps_and_bounds_without_changing_disabled_values() {
    let snap = Snap {
        grid: 2.,
        angle: 15.,
    };
    assert_eq!(snap.position([3.2, 149.], 140.), [4., 140.]);
    assert_eq!(snap.heading(358.), 0.);
    assert_eq!(snap.heading(-16.), 345.);
    assert_eq!(Snap::default().heading(-0.).to_bits(), (-0f32).to_bits());
    assert_eq!(
        Snap::default().position([2.123, 3.456], 140.),
        [2.123, 3.456]
    );
}

#[test]
fn heading_drag_preserves_offset_wraps_north_and_keeps_no_op_bits() {
    let vector = |a: f32| [a.to_radians().sin(), a.to_radians().cos()];
    let mut drag = HeadingDrag::new(350., vector(355.)).unwrap();
    drag.update(vector(15.));
    assert!((drag.heading - 10.).abs() < 0.0001);
    drag.update([0., 0.]);
    assert!((drag.heading - 10.).abs() < 0.0001);
    drag.update([f32::NAN, 0.]);
    assert!((drag.heading - 10.).abs() < 0.0001);
    let mut noop = HeadingDrag::new(-0., [0., 1.]).unwrap();
    noop.update([0., 1.]);
    assert_eq!(noop.heading.to_bits(), (-0f32).to_bits());
    assert!(HeadingDrag::new(0., [0., 0.]).is_none());
}

fn preview_palette() -> crate::assets::visual::Palette {
    crate::assets::visual::Palette {
        source: "test".into(),
        sha256: String::new(),
        colors: (0..=255).map(|i| [i, 255 - i, i / 2]).collect(),
    }
}

#[test]
fn preview_mesh_ownership_uses_source_indices_after_omitted_records() {
    let mut doc = fixture();
    let record = doc.sections[2][4..].to_vec();
    let mut records = 3u32.to_le_bytes().to_vec();
    let mut unknown = record.clone();
    unknown[0] = 250;
    records.extend(unknown);
    records.extend(&record);
    records.extend(&record);
    doc.sections[2] = Arc::new(records);
    let snapshot = doc.preview(&preview_palette()).unwrap();
    assert_eq!(snapshot.object_indices, vec![1, 2]);
    assert_eq!(snapshot.primitive_ranges.len(), 2);
    assert_eq!(snapshot.primitive_ranges[0].start, 0);
    assert_eq!(
        snapshot.primitive_ranges[0].end,
        snapshot.primitive_ranges[1].start
    );
    assert_eq!(snapshot.primitive_ranges[1].end, snapshot.primitives.len());
    assert!(snapshot.primitive_ranges.iter().all(|r| !r.is_empty()));
}

#[test]
fn unsaved_preview_matches_game_geometry_without_mutating_document_or_history() {
    let mut history = History::new(fixture());
    let before = history.document.clone();
    let mut object = history.document.record(Layer::Objects, 0);
    object.values = vec![17.12345, 21.67891, 253.125];
    history
        .document
        .put_record(Layer::Objects, 0, &object)
        .unwrap();
    history.document.flatten(0.7654321).unwrap();
    history.document.set_property(0, 81).unwrap();
    history.commit(before.clone());
    let saved_state = history.document.clone();
    let palette = preview_palette();
    let snapshot = history.document.preview(&palette).unwrap();
    assert_eq!(snapshot.terrain.heights, *history.document.sections[8]);
    assert_eq!(snapshot.terrain.water_level, 81. * (18. / 255.));
    assert!(snapshot.omitted.is_empty());
    let track = crate::assets::track::Track::decode(&history.document.encode().unwrap()).unwrap();
    let visual = crate::assets::visual::track(
        &track,
        Path::new("test.track"),
        &palette,
        false,
        crate::assets::visual::TrackUse::Preview,
        0,
        Some("off"),
    )
    .unwrap();
    assert_eq!(
        snapshot.primitives,
        crate::assets::visual::Payload::read(&visual)
            .unwrap()
            .primitives()
            .unwrap()
    );
    let (colors, _, _) = crate::assets::visual::terrain_colors(&palette, true).unwrap();
    let [r, g, b] = colors[2];
    assert_eq!(&snapshot.rgba[..4], &[r, g, b, 255]);
    assert!(history.document.same_content(&saved_state));
    assert!(history.dirty());
    history.undo();
    assert!(history.document.same_content(&before));
    assert!(!history.dirty());
}

#[test]
fn preview_preserves_unknown_objects_and_only_invalidates_visual_changes() {
    let mut doc = fixture();
    let original = doc.clone();
    doc.set_text(0, "New name").unwrap();
    assert!(doc.same_preview(&original));
    let mut route = doc.record(Layer::Racing, 0);
    route.values[0] += 1.;
    doc.put_record(Layer::Racing, 0, &route).unwrap();
    assert!(doc.same_preview(&original));
    let objects = Arc::make_mut(&mut doc.sections[2]);
    objects[4] = 250;
    let before = doc.clone();
    let snapshot = doc.preview(&preview_palette()).unwrap();
    assert_eq!(snapshot.omitted, vec![(250, 3, 1)]);
    assert!(snapshot.primitives.is_empty());
    assert!(doc.same_content(&before));
    assert!(!doc.same_preview(&original));
    for id in 0..14 {
        Arc::make_mut(&mut doc.sections[7])[id] = id as u8;
    }
    let palette = preview_palette();
    let snapshot = doc.preview(&palette).unwrap();
    let (colors, _, _) = crate::assets::visual::terrain_colors(&palette, true).unwrap();
    for (id, normalized) in crate::terrain_data::GR2_SURFACES.into_iter().enumerate() {
        assert_eq!(
            &snapshot.rgba[id * 4..id * 4 + 3],
            &colors[usize::from(normalized)]
        );
    }
}

fn fixture() -> Document {
    static DATA: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    Document::decode(DATA.get_or_init(|| {
        let mut s: [Arc<Vec<u8>>; 10] =
            std::array::from_fn(|_| Arc::new(0u32.to_le_bytes().to_vec()));
        s[0] = Arc::new(
            [
                vec![0, 57, 0, 0, 100, 23, 255, 5],
                b"Test\0".to_vec(),
                vec![2],
                b"A\0".to_vec(),
                vec![0],
                (0..14).collect(),
            ]
            .concat(),
        );
        let mut grid = 8u32.to_le_bytes().to_vec();
        for i in 0..8 {
            for v in [120.12345 + i as f32, 100.23456, 90.] {
                grid.extend(v.to_le_bytes());
            }
        }
        s[1] = Arc::new(grid);
        let mut objects = 1u32.to_le_bytes().to_vec();
        objects.push(10);
        for f in [20.12345f32, 30.23456, 135.] {
            objects.extend(f.to_le_bytes());
        }
        objects.push(3);
        s[2] = Arc::new(objects);
        let mut gates = 1u32.to_le_bytes().to_vec();
        for f in [50.125f32, 50., 90., 20.25] {
            gates.extend(f.to_le_bytes());
        }
        s[3] = Arc::new(gates);
        let mut poly = 1u32.to_le_bytes().to_vec();
        poly.push(3);
        for f in [10.12345f32, 20., 30., 40., 50., 60.] {
            poly.extend(f.to_le_bytes());
        }
        s[4] = Arc::new(poly);
        let mut route = 1u32.to_le_bytes().to_vec();
        for f in [25.12345f32, 30.23456, -0., 5.123456, -1.25] {
            route.extend(f.to_le_bytes());
        }
        s[5] = Arc::new(route);
        s[7] = Arc::new(compress(&vec![2; 2048 * 2048]).unwrap());
        s[8] = Arc::new(
            compress(
                &(0..256 * 256)
                    .flat_map(|_| 0.8123457f32.to_le_bytes())
                    .collect::<Vec<_>>(),
            )
            .unwrap(),
        );
        let mut jpeg = vec![];
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
            .encode(&[0; 12], 2, 2, image::ExtendedColorType::Rgb8)
            .unwrap();
        s[9] = Arc::new(compress(&jpeg).unwrap());
        assemble(&s)
    }))
    .unwrap()
}

#[test]
fn no_op_is_byte_identical_including_strings_signed_zero_styles_and_opaque_sections() {
    let d = fixture();
    let bytes = assemble(&d.source.encoded);
    assert_eq!(d.encode().unwrap(), bytes);
    assert_eq!(d.text(0), "Test\0");
    assert_eq!(d.record(Layer::Objects, 0).style, 3);
    assert_eq!(
        d.record(Layer::Racing, 0).values[2].to_bits(),
        (-0.0f32).to_bits()
    );
    assert_eq!(d.height(199, 201).to_bits(), 0.8123457f32.to_bits());
    assert_eq!(Document::decode(&bytes).unwrap().encode().unwrap(), bytes);
}

#[test]
fn controlled_edit_only_changes_requested_field_and_preview() {
    let mut d = fixture();
    let original = d.source.encoded.clone();
    let route = d.sections[5].clone();
    let mut r = d.record(Layer::Objects, 0);
    r.values[0] = 21.12345;
    d.put_record(Layer::Objects, 0, &r).unwrap();
    let encoded = d.encode().unwrap();
    let sections = container_sections(&encoded).unwrap();
    for i in [0, 1, 3, 4, 5, 6, 7, 8] {
        assert_eq!(sections[i], original[i], "section {i}");
    }
    assert_ne!(
        sections[9], original[9],
        "a moved object redraws the preview"
    );
    let changed: Vec<_> = sections[2]
        .iter()
        .zip(original[2].iter())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, _)| i)
        .collect();
    assert!(!changed.is_empty() && changed.iter().all(|i| (5..9).contains(i)));
    let reloaded = Document::decode(&encoded).unwrap();
    assert_eq!(
        reloaded.record(Layer::Objects, 0).values[0].to_bits(),
        r.values[0].to_bits()
    );
    assert_eq!(reloaded.sections[5], route);
    crate::assets::track::Track::decode(&encoded).unwrap();
}

#[test]
fn metadata_edit_preserves_other_strings_tail_and_compressed_streams() {
    let mut d = fixture();
    let original = d.sections[0].clone();
    d.set_text(1, "New author 🎨").unwrap();
    assert_eq!(d.text(0), "Test\0");
    assert_eq!(d.text(1), "New author 🎨");
    assert_eq!(
        &d.sections[0][d.sections[0].len() - 14..],
        &original[original.len() - 14..]
    );
    let encoded = container_sections(&d.encode().unwrap()).unwrap();
    for (i, s) in encoded.iter().enumerate().skip(1) {
        assert_eq!(s, &d.source.encoded[i]);
    }
}

#[test]
fn native_brush_interpolates_strokes_and_retains_float_precision_and_history() {
    let mut h = History::new(fixture());
    let before = h.document.clone();
    h.document
        .brush([20., 30.], [40., 30.], 0.1, Brush::Surface(13))
        .unwrap();
    h.commit(before.clone());
    assert!(h.dirty());
    for x in 161..320 {
        assert_eq!(h.document.surface(x, 241), 13);
    }
    h.undo();
    assert!(!h.dirty());
    assert!(h.document.same_content(&before));
    h.redo();
    assert!(h.dirty());
    h.mark_saved();
    assert!(!h.dirty());
    let snapshot = h.document.clone();
    h.document
        .brush([100., 100.], [100., 100.], 0.01, Brush::Height(0.12345678))
        .unwrap();
    h.commit(snapshot);
    assert_eq!(
        h.document.height(100, 100).to_bits(),
        0.12345678f32.to_bits()
    );
    assert_eq!(
        h.document.height(101, 100).to_bits(),
        0.8123457f32.to_bits()
    );
    let round = Document::decode(&h.document.encode().unwrap()).unwrap();
    assert_eq!(round.height(100, 100).to_bits(), 0.12345678f32.to_bits());
    h.undo();
    assert!(!h.dirty());
    h.redo();
    assert!(h.dirty());
}

#[test]
fn first_ai_node_rotates_complete_records_preserves_other_sections_and_round_trips() {
    let mut original = fixture();
    for index in 1..4 {
        original
            .put_record(
                Layer::Racing,
                index,
                &Record {
                    kind: 0,
                    style: 0,
                    values: vec![index as f32 * 20., 50., index as f32 * 75., -0., 4.],
                },
            )
            .unwrap();
    }
    let mut history = History::new(original.clone());
    history.document.set_first_ai_node(2).unwrap();
    history.commit(original.clone());
    assert!(history.dirty());
    let reordered = &history.document;
    assert_eq!(reordered.count(Layer::Racing), 4);
    for (new_index, old_index) in [2, 3, 0, 1].into_iter().enumerate() {
        // Compare bytes, including signed zeros and every authored guidance field.
        assert_eq!(
            &reordered.sections[5][4 + new_index * 20..4 + (new_index + 1) * 20],
            &original.sections[5][4 + old_index * 20..4 + (old_index + 1) * 20]
        );
    }
    for section in (0..10).filter(|&section| section != 5) {
        assert_eq!(reordered.sections[section], original.sections[section]);
    }
    let root = std::env::temp_dir().join(crate::profiles::new_id());
    std::fs::create_dir(&root).unwrap();
    let path = root.join("first-node.track");
    let saved = save_as(reordered, &path, None).unwrap();
    let reopened = Document::open(&path).unwrap();
    // Saving an edited track regenerates its schematic thumbnail.
    for section in 0..9 {
        assert_eq!(reopened.sections[section], reordered.sections[section]);
    }
    assert_eq!(reopened.encode().unwrap(), saved);
    crate::assets::track::Track::decode(&saved).unwrap();
    history.undo();
    assert!(!history.dirty());
    assert!(history.document.same_content(&original));
    assert!(!history.can_undo());
    history.redo();
    assert_eq!(history.document.encode().unwrap(), saved);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn first_ai_node_rejects_missing_nodes_and_first_node_is_a_no_op() {
    for mut document in [Document::create(&NewTrack::default()).unwrap(), fixture()] {
        let before = document.clone();
        for index in [document.count(Layer::Racing), usize::MAX] {
            assert!(document.set_first_ai_node(index).is_err());
            assert!(document.same_content(&before));
        }
        if document.count(Layer::Racing) > 0 {
            document.set_first_ai_node(0).unwrap();
            let mut history = History::new(before.clone());
            history.document = document;
            history.commit(before);
            assert!(!history.dirty());
            assert!(!history.can_undo());
        }
    }
}

#[test]
fn route_moves_preserve_guidance_and_unknown_objects_round_trip() {
    let mut d = fixture();
    let mut r = d.record(Layer::Racing, 0);
    let heading = r.values[2].to_bits();
    let offsets = r.values[3..].to_vec();
    r.values[0] = 99.12345;
    d.put_record(Layer::Racing, 0, &r).unwrap();
    let moved = d.record(Layer::Racing, 0);
    assert_eq!(moved.values[2].to_bits(), heading);
    assert_eq!(moved.values[3..], offsets);
    Arc::make_mut(&mut d.sections[2])[4] = 250;
    Arc::make_mut(&mut d.sections[2])[17] = 240;
    let reopened = Document::decode(&d.encode().unwrap()).unwrap();
    assert_eq!(reopened.record(Layer::Objects, 0).kind, 250);
    assert_eq!(reopened.record(Layer::Objects, 0).style, 240);
    let mut r = reopened.record(Layer::Objects, 0);
    r.values[0] = 50.;
    d.put_record(Layer::Objects, 0, &r).unwrap();
    assert!(d.put_record(Layer::Objects, 1, &r).is_err());
}

#[test]
fn malformed_lengths_counts_coordinates_streams_and_preview_are_rejected() {
    let d = fixture();
    let bytes = d.encode().unwrap();
    for n in [0, 6, 7, 94, bytes.len() - 1] {
        assert!(Document::decode(&bytes[..n]).is_err());
    }
    for (offset, value) in [(6, 9), (7, 79), (15, 255)] {
        let mut b = bytes.clone();
        b[offset] = value;
        assert!(Document::decode(&b).is_err());
    }
    for section in [1, 2, 3, 4, 5, 6] {
        let mut sections = d.source.encoded.clone();
        Arc::make_mut(&mut sections[section])[..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Document::decode(&assemble(&sections)).is_err());
    }
    let mut sections = d.source.encoded.clone();
    Arc::make_mut(&mut sections[1])[4..8].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(Document::decode(&assemble(&sections)).is_err());
    for section in [7, 8, 9] {
        let mut sections = d.source.encoded.clone();
        Arc::make_mut(&mut sections[section])[5..13].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(Document::decode(&assemble(&sections)).is_err());
    }
    let mut sections = d.source.encoded.clone();
    sections[9] = Arc::new(compress(b"not jpeg").unwrap());
    assert!(Document::decode(&assemble(&sections)).is_err());
}

#[test]
fn save_failure_preserves_existing_files_and_success_reopens() {
    let root = std::env::temp_dir().join(crate::profiles::new_id());
    std::fs::create_dir(&root).unwrap();
    let path = root.join("test.track");
    let d = fixture();
    let bytes = d.encode().unwrap();
    let saved = save_as(&d, &path, None).unwrap();
    assert_eq!(saved, bytes);
    assert!(save_as(&d, &path, None).is_err());
    assert!(save_as(&d, &path, Some(b"wrong snapshot")).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    let mut edited = d.clone();
    edited
        .brush([10., 10.], [20., 10.], 1., Brush::Surface(0))
        .unwrap();
    save_as(&edited, &path, Some(&bytes)).unwrap();
    assert_eq!(Document::open(&path).unwrap().surface(100, 80), 0);
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn representative_bundled_revision8_files_round_trip_and_single_cell_edits_reopen_in_rr() {
    let root = Path::new(env!("GAME_ROOT")).join("assets/tracks");
    let mut count = 0;
    {
        for file in std::fs::read_dir(root.join("RR")).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|s| s != "track") {
                continue;
            }
            let bytes = read_bounded(&path, MAX_SIZE).unwrap();
            let mut d =
                Document::decode(&bytes).unwrap_or_else(|e| panic!("{}: {e:#}", path.display()));
            assert_eq!(d.encode().unwrap(), bytes, "{}", path.display());
            let original = d.source.encoded.clone();
            let point = [d.size() * 128. / 255.; 2];
            d.brush(point, point, 0.01, Brush::Height(0.12345678))
                .unwrap();
            let saved = d.encode().unwrap();
            Document::decode(&saved).unwrap();
            crate::assets::track::Track::decode(&saved).unwrap();
            let sections = container_sections(&saved).unwrap();
            for i in 0..8 {
                assert_eq!(sections[i], original[i]);
            }
            count += 1;
        }
    }
    assert!(count > 0);
}

#[test]
fn placement_deletion_and_guidance_limits_are_transactional() {
    let mut d = fixture();
    let original = d.clone();
    let mut route = Record {
        kind: 0,
        style: 0,
        values: vec![80., 80., 45., 5., 5.],
    };
    assert!(d.put_record(Layer::Racing, 1, &route).is_err());
    assert!(d.same_content(&original));
    route.values[3] = -5.;
    d.put_record(Layer::Racing, 1, &route).unwrap();
    assert_eq!(d.count(Layer::Racing), 2);
    d.delete_record(Layer::Racing, 1).unwrap();
    assert!(d.same_content(&original));
    let object = Record {
        kind: 10,
        style: 8,
        values: vec![50., 50., 90.],
    };
    d.put_record(Layer::Objects, 1, &object).unwrap();
    assert_eq!(d.record(Layer::Objects, 1).style, 8);
    d.delete_record(Layer::Objects, 1).unwrap();
    assert!(d.same_content(&original));
    let pit = Record {
        kind: 1,
        style: 0,
        values: vec![60., 60., 90.],
    };
    for _ in 0..8 {
        d.put_record(Layer::Objects, d.count(Layer::Objects), &pit)
            .unwrap();
    }
    let before = d.clone();
    assert!(
        d.put_record(Layer::Objects, d.count(Layer::Objects), &pit)
            .is_err()
    );
    assert!(d.same_content(&before));
    let before = d.clone();
    assert!(d.delete_record(Layer::Starts, 7).is_err());
    assert!(d.delete_record(Layer::Starts, 6).is_err());
    assert!(d.delete_record(Layer::Starts, 5).is_err());
    assert_eq!(d.count(Layer::Starts), 8);
    assert!(d.same_content(&before));
}

#[test]
fn unsaved_documents_read_like_their_saved_track_without_compression() {
    let mut doc = fixture();
    let mut record = doc.record(Layer::Objects, 0);
    record.values[0] += 3.;
    doc.put_record(Layer::Objects, 0, &record).unwrap();
    doc.flatten(0.25).unwrap();
    doc.set_defaults(Defaults {
        use_gr1_objects: true,
        ..doc.defaults()
    })
    .unwrap();
    let preview = doc.game_track().unwrap();
    let saved = crate::assets::track::Track::decode(&doc.encode().unwrap()).unwrap();
    // The raw container differs (no LZMA streams); every decoded field matches.
    let fields = |track: &crate::assets::track::Track| {
        let mut value = track.decoded_value();
        for key in [
            "main_data_end",
            "trailer_bytes",
            "trailer_sha256",
            "course_sha256",
            "records",
        ] {
            value.as_object_mut().unwrap().remove(key);
        }
        value
    };
    assert_eq!(fields(&preview), fields(&saved));
    assert_eq!(preview.land, saved.land);
    assert_eq!(preview.heights, saved.heights);
    assert_eq!(preview.water_level(), saved.water_level());
    assert!(preview.gr2.as_ref().unwrap().defaults.use_gr1_objects);
    assert!(
        crate::assets::gr2::decode_unpacked(&[], vec![], vec![]).is_err(),
        "unpacked maps must have native sizes"
    );
}
