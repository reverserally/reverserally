#[cfg(test)]
pub(crate) mod tests {
    use crate::assets::car_hd::storage::*;
    use crate::assets::car_hd::*;
    use crate::assets::sha256;
    use crate::physics::world::MAX_DRIVERS;
    use crate::session::metadata::{Driver, Metadata};
    use serde_json::json;

    /// A presentation that only refers to its HD model.
    fn visual(driver: &Driver) -> crate::assets::visual::Car {
        crate::assets::visual::Car {
            hd_model_id: driver.hd_model_id.clone(),
            ..Default::default()
        }
    }

    /// A real session's metadata carrying this roster and model table.
    pub(crate) fn metadata(roster: Vec<Driver>, hd_models: Table) -> Metadata {
        let root = std::env::temp_dir().join(crate::profiles::new_id());
        std::fs::create_dir(&root).unwrap();
        let assets = std::path::Path::new(env!("GAME_ROOT")).join("assets");
        let options = json!({
            "track": assets.join("../fixtures/oval.trk"),
            "car_index":0, "car": assets.join("cars/RR/ReverseRally.car"),
            "palette": assets.join("palettes/RR/ReverseRally.pal"),
            "no_scenery": true,
        });
        let session =
            crate::session::Session::with_settings(&options, &root, Default::default()).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        Metadata {
            roster,
            hd_models: hd_models.into(),
            ..session.metadata
        }
    }

    /// An admission carrying this session metadata.
    fn presentation(metadata: Metadata) -> crate::lan::Presentation {
        crate::lan::Presentation {
            launch: crate::session::Launch {
                metadata,
                visuals: Default::default(),
                track: Default::default(),
                controls: None,
            },
            payload: Default::default(),
        }
    }

    #[test]
    fn replays_find_hd_models_again_in_their_recorded_pack_or_draw_sd() {
        let pack = std::path::Path::new(env!("GAME_ROOT")).join("assets/cars/RR/ReverseRally.car");
        // A tuned car keeps its look, so its model is found again too.
        let entries: Vec<crate::assets::launch::Entry> = serde_json::from_value(json!([
            {"car":pack,"car_index":0,"car_tuning":{"power":1.2,"grip":{"tarmac":0.9}}},
            {"car":pack,"car_index":1}
        ]))
        .unwrap();
        let (_, mut roster) =
            crate::assets::launch::roster(&entries, std::path::Path::new("."), None, false, 0)
                .unwrap();
        let table = intern(&mut roster).unwrap();
        assert_eq!(table.len(), 2);
        let palette = crate::assets::visual::Palette::load(
            Some(concat!(
                env!("GAME_ROOT"),
                "/assets/palettes/RR/ReverseRally.pal"
            )),
            &[],
        )
        .unwrap();
        let visuals = ["Player", "Driver 2"]
            .into_iter()
            .zip(&roster)
            .map(|(id, player)| {
                (
                    id.to_owned(),
                    crate::assets::visual::car(player, &palette, "test").unwrap(),
                )
            })
            .collect();
        // A replay keeps the ids, not the table.
        let stored = crate::session::Launch {
            metadata: metadata(roster, Table::new()),
            visuals,
            track: Default::default(),
            controls: None,
        };
        let mut launch = stored.clone();
        restore(&mut launch).unwrap();
        assert_eq!(*launch.metadata.hd_models, table);
        assert_eq!(launch.metadata.roster, stored.metadata.roster);
        assert_eq!(launch.visuals, stored.visuals);
        // A pack that moved away, or now holds another model, draws SD.
        let mut changed = stored;
        changed.metadata.roster[0].car = "missing.car".into();
        changed.metadata.roster[1].hd_model_id = Some("0".repeat(64));
        restore(&mut changed).unwrap();
        assert!(changed.metadata.hd_models.is_empty());
        for entry in &changed.metadata.roster {
            assert!(entry.hd_model_id.is_none());
        }
        for visual in changed.visuals.values() {
            assert!(visual.hd_model_id.is_none());
        }
    }

    #[test]
    fn large_models_keep_hd_and_roundtrip_through_replay_and_multiplayer() {
        let model = Model {
            texture: None,
            texcoords: vec![],
            textured: Default::default(),
            vertices: vec![[1.2345678e-25, 2.3456789e-26, 3.456789e-27]; 16384],
            normals: vec![[0.12345679, 0.2345679, 0.34567893]; 16384],
            indices: (0..MAX_TRIANGLES as u32 * 3).collect(),
            paints: vec![Paint::Linear([0.12345679, 0.2345679, 0.34567893]); MAX_TRIANGLES],
            parts: vec![Part::Body; MAX_TRIANGLES],
            lights: [
                (0, Light::Headlight),
                (MAX_TRIANGLES - 1, Light::BrakeLight),
            ]
            .into(),
            wheel_style: WheelStyle::Sphere,
            wheel_radius: None,
            wheel_width: None,
            wheel_rim: None,
            head_style: HeadStyle::Sphere,
        };
        model.validate().unwrap();
        // Every wheel radius form travels with its model.
        let radii = [
            None,
            Some(WheelRadius::All(0.51)),
            Some(WheelRadius::Each([
                Some(0.51),
                Some(0.51),
                None,
                Some(0.495),
            ])),
            Some(WheelRadius::Each([None, None, Some(0.45), None])),
        ];
        let mut roster: Vec<_> = (0..4)
            .map(|i| {
                let mut model = model.clone();
                model.vertices[0][0] = i as f32;
                model.wheel_radius = radii[i];
                // Widths and rims travel the same way.
                if i == 2 {
                    model.wheel_width = Some(WheelWidth::Each([Some(0.3), Some(0.3), None, None]));
                    model.wheel_rim = Some(WheelRim {
                        color: 29,
                        ..WheelRim::default()
                    });
                }
                Driver {
                    hd_model: Some(model),
                    ..Default::default()
                }
            })
            .collect();
        // Sizes as the JSON tree that identities hash and replays store.
        assert!(
            serde_json::to_vec(&json!(roster[0].hd_model))
                .unwrap()
                .len()
                > 2 * 1024 * 1024
        );
        // A single radius keeps the JSON, and so the identity, that released
        // builds stored for their scalar wheel_radius.
        let mut released = json!(roster[0].hd_model);
        released["wheel_radius"] = json!(0.51f32);
        assert_eq!(identity(roster[1].hd_model.as_ref().unwrap()).unwrap(), {
            released["vertices"][0][0] = json!(1f32);
            sha256(&serde_json::to_vec(&released).unwrap())
        });
        let table = intern(&mut roster).unwrap();
        assert_eq!(table.len(), 4);
        assert_eq!(
            roster
                .iter()
                .map(|p| table[p.hd_model_id.as_ref().unwrap()].wheel_radius)
                .collect::<Vec<_>>(),
            radii
        );
        let stored = |i: usize| &table[roster[i].hd_model_id.as_ref().unwrap()];
        assert_eq!(stored(2).wheel_rim.unwrap().color, 29);
        assert_eq!(stored(2).wheel_width.unwrap().get(1), Some(0.3));
        assert!(stored(1).wheel_rim.is_none() && stored(1).wheel_width.is_none());
        assert!(serde_json::to_vec(&json!(table)).unwrap().len() > 8 * 1024 * 1024);
        validate(&roster, &table).unwrap();
        for player in &roster {
            assert!(player.hd_model_id.is_some() && player.hd_warning.is_none());
            assert!(resolve(&visual(player), &table).unwrap().hd_model.is_some());
        }
        let compact = json!({"roster":roster,"hd_models":table});
        let ready = json!({"metadata":compact});
        let binary = crate::recording::encode_value(&ready).unwrap();
        assert_eq!(crate::recording::decode_value(&binary).unwrap(), ready);
        use crate::lan::{
            Message, Packet,
            transport::{self, Peer},
        };
        // Production admission also carries the table in the checkpoint.
        let launch = presentation(metadata(roster, table));
        let packet = Packet::new(Message::Welcome {
            phase: crate::lan::Phase::Ready,
            revision: 1,
            driver: Some("Player".into()),
            checkpoint: None,
            launch: Some(Box::new(launch.clone())),
            metadata: json!({"physics":compact}),
            schema: json!({}),
            assets: vec![],
            hz: 30,
        });
        let wire = transport::encode(packet).unwrap();
        let decoded = transport::decode(&wire[4..], Peer::Host, false).unwrap();
        let Message::Welcome {
            launch: received, ..
        } = decoded.message
        else {
            panic!()
        };
        assert_eq!(*received.unwrap(), launch);
        let mut invalid = model;
        invalid.indices[0] = u32::MAX;
        assert!(
            intern(&mut [Driver {
                hd_model: Some(invalid),
                ..Default::default()
            }])
            .is_err()
        );
        assert!(intern(&mut vec![Driver::default(); MAX_DRIVERS + 1]).is_err());
    }

    #[test]
    fn twenty_four_cars_share_one_model_and_reject_missing_or_changed_geometry() {
        let (_, entry) = crate::car_hd_texture_tests::fixture();
        let model = decode_glb(crate::car_hd_texture_tests::SYNTHETIC_GLB, &entry).unwrap();
        let mut roster = vec![
            Driver {
                hd_model: Some(model.clone()),
                ..Default::default()
            };
            24
        ];
        let before = serde_json::to_vec(&json!(roster)).unwrap().len();
        let table = intern(&mut roster).unwrap();
        validate(&roster, &table).unwrap();
        assert_eq!(table.len(), 1);
        assert!(serde_json::to_vec(&json!([roster, table])).unwrap().len() < before / 10);
        assert_eq!(
            resolve(&visual(&roster[23]), &table).unwrap().hd_model,
            Some(model)
        );
        // The same compact shape travels through replay metadata and admission.
        let ready = json!({"metadata":{"roster":roster,"hd_models":table}});
        let binary = crate::recording::encode_value(&ready).unwrap();
        assert_eq!(crate::recording::decode_value(&binary).unwrap(), ready);
        use crate::lan::{
            Message, Packet,
            transport::{self, Peer},
        };
        let launch = presentation(metadata(roster.clone(), table.clone()));
        let packet = Packet::new(Message::Welcome {
            phase: crate::lan::Phase::Ready,
            revision: 1,
            driver: Some("Player".into()),
            checkpoint: None,
            launch: Some(Box::new(launch.clone())),
            metadata: json!({}),
            schema: json!({}),
            assets: vec![],
            hz: 30,
        });
        let wire = transport::encode(packet).unwrap();
        let decoded = transport::decode(&wire[4..], Peer::Host, false).unwrap();
        let Message::Welcome {
            launch: received, ..
        } = decoded.message
        else {
            panic!()
        };
        assert_eq!(*received.unwrap(), launch);
        assert!(validate(&roster, &Table::new()).is_err());
        let mut bad = table;
        let id = roster[0].hd_model_id.as_ref().unwrap();
        bad.get_mut(id).unwrap().vertices[0][0] = 99.;
        assert!(validate(&roster, &bad).is_err());
    }
}
