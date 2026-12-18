#[cfg(test)]
mod stand_tests {
    use crate::assets::visual::{self, Palette};
    use crate::session::*;
    use crate::track_editor::{Document, Layer, Record};
    use serde_json::json;
    use std::path::{Path, PathBuf};

    #[test]
    fn gr2_stand_crowds_follow_session_car_count_without_changing_cached_bases_or_world() {
        let directory =
            std::env::temp_dir().join(format!("rr-stands-{}", crate::profiles::new_id()));
        std::fs::create_dir_all(&directory).unwrap();
        let assets = PathBuf::from(env!("GAME_ROOT")).join("assets");
        let mut document = Document::create(&Default::default()).unwrap();
        for (i, (kind, style)) in [(77, 0), (77, 1), (83, 0), (73, 0)].into_iter().enumerate() {
            document
                .put_record(
                    Layer::Objects,
                    i,
                    &Record {
                        kind,
                        style,
                        values: vec![25. + i as f32 * 25., 40., 37.],
                    },
                )
                .unwrap();
        }
        let path = directory.join("stands.track");
        let roster = directory.join("roster.json");
        let cache = directory.join("scenery");
        let mut captures = Vec::new();
        // Return to one car after warming the cache with a populated session.
        for cars in [1, 2, 1] {
            std::fs::write(&path, document.encode().unwrap()).unwrap();
            std::fs::write(
                &roster,
                serde_json::to_vec(&vec![
                    json!({
                        "car":assets.join("cars/RR/ReverseRally.car"), "car_index":0, "controller":"human",
                    });
                    cars
                ])
                .unwrap(),
            )
            .unwrap();
            let options = json!({"track":path, "roster":roster,
                "palette":assets.join("palettes/RR/ReverseRally.pal"), "scenery_cache":cache});
            let session = Session::new(&options, &directory).unwrap();
            let before = session.world.fields();
            let (launch, payload) = session.launch(&options).unwrap();
            assert_eq!(session.world.fields(), before);
            let primitives = payload.primitives().unwrap();
            assert_eq!(
                launch.track.scenery.cache_status,
                if captures.is_empty() { "stored" } else { "hit" }
            );
            captures.push(primitives);
            let (_, disabled) = session.launch(&json!({"no_scenery":true})).unwrap();
            assert!(disabled.primitives().unwrap().is_empty());
        }
        assert_eq!(captures[0], captures[2]);
        assert!(captures[1].starts_with(&captures[0]));
        let crowd = &captures[1][captures[0].len()..];
        assert!(crowd.iter().any(|p| p.kind == 205));
        assert!(crowd.iter().any(|p| p.kind == 211));
        assert!(
            crowd
                .iter()
                .all(|p| matches!(p.kind, 205 | 211) && p.shape == "box")
        );
        for person in crowd.as_chunks::<3>().0 {
            assert!(
                person[..2]
                    .iter()
                    .all(|p| (148..=188).contains(&p.color) && p.color % 4 == 0)
            );
            assert_eq!(person[2].color, crate::gr2_objects::Paint::Grey.rgb());
        }
        // Direct GR1 stands retain their populated native recipe for one car.
        let track = crate::assets::track::Track::decode(include_bytes!(
            "../../../assets/tracks/RR/kaward.trk"
        ))
        .unwrap();
        let palette = Palette::load(
            Some(
                assets
                    .join("palettes/RR/ReverseRally.pal")
                    .to_str()
                    .unwrap(),
            ),
            &[],
        )
        .unwrap();
        let views: Vec<_> = [1, 2]
            .map(|cars| {
                visual::track(
                    &track,
                    Path::new("kaward.trk"),
                    &palette,
                    false,
                    visual::TrackUse::Race { cars },
                    0,
                    Some("off"),
                )
                .unwrap()
            })
            .into();
        assert_eq!(
            visual::Payload::read(&views[0]).unwrap().scenery,
            visual::Payload::read(&views[1]).unwrap().scenery
        );
        std::fs::remove_dir_all(directory).unwrap();
    }
}

#[cfg(all(test, feature = "android-spike"))]
mod asset_import_gr2_tests {
    use crate::assets;
    #[test]
    fn unfinished_gr2_track_needs_neither_ai_routes_nor_race_checkpoints_to_import() {
        let root =
            std::env::temp_dir().join(format!("rr-import-gr2-{}", crate::profiles::new_id()));
        let data = root.join("data");
        let src = root.join("src");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&src).unwrap();
        let bytes =
            crate::track_editor::Document::create(&crate::track_editor::NewTrack::default())
                .unwrap()
                .encode()
                .unwrap();
        let decoded = assets::track::Track::decode(&bytes).unwrap();
        assert!(decoded.ai_line.is_empty());
        assert!(decoded.checkpoints.is_empty());
        let source = src.join("Unfinished.track");
        std::fs::write(&source, &bytes).unwrap();
        let report = reverserally_engine::asset_import::import(
            &data,
            &[reverserally_engine::asset_import::Source {
                name: "Unfinished.track".into(),
                path: source,
            }],
        )
        .unwrap();
        assert_eq!(report.imported, 1);
        let _ = std::fs::remove_dir_all(&root);
    }
}
