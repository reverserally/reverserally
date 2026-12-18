//! Cross-layer physics + LAN state round-trip test.
#![cfg(test)]
use crate::assets::{car, track::Track};
use crate::physics::{
    math::V3,
    objects, persistence,
    records::ObjectRecord,
    spatial::Objects,
    world::{IDS, Participant, Settings, World},
};
use std::path::Path;
fn source() -> (Track, car::Car) {
    let root = Path::new(env!("GAME_ROOT"));
    let track =
        Track::decode(&std::fs::read(root.join("assets/tracks/RR/kaward.trk")).unwrap()).unwrap();
    let car =
        car::decode_pack(&std::fs::read(root.join("assets/cars/RR/ReverseRally.car")).unwrap())
            .unwrap()
            .remove(0);
    (track, car)
}

fn construct(track: &Track, car: &car::Car, count: usize) -> World {
    let participants: Vec<_> = (0..count)
        .map(|i| Participant {
            id: IDS[i].into(),
            car: car.clone(),
            skill: None,
        })
        .collect();
    World::construct(
        track,
        &participants,
        0,
        Settings::default(),
        0,
        None,
        count > 6,
    )
    .unwrap()
}

fn object(kind: u8, p: V3) -> ObjectRecord {
    let mut object = ObjectRecord::default();
    object.raw[0] = kind;
    object.set_vec(4, p);
    object.set_vec(16, [0.8, 0.3, 0.6]);
    object.set(32, 0.001);
    object.set(48, 0.8);
    if kind == 36 {
        object.raw[28] = 1;
        object.raw[29] = 1;
    }
    object
}

fn records(values: impl IntoIterator<Item = ObjectRecord>) -> Objects {
    let mut all = vec![ObjectRecord::default(); 6];
    all.extend(values);
    all.into()
}

fn same(a: &World, b: &World) {
    let differing = a.differing_fields(b);
    assert!(differing.is_empty(), "World fields differ: {differing:?}");
}

#[test]
fn network_state_carries_every_field_a_race_changes() {
    let (track, car) = source();
    let mut w = construct(&track, &car, 2);
    let schema = crate::recording::Schema::new(&w);
    let network = crate::lan::state::State::new(&w).unwrap();
    w.tick = 900;
    w.retired_at[1] = Some(812);
    w.scenery_penalty_ticks[0] = 40;
    w.bollard_wheels[1] = 3;
    let image = network.capture(&w, &serde_json::Value::Null, None).unwrap();
    let complete = network.complete(&image).unwrap();
    assert_eq!(schema.decode_binary(&complete).unwrap().0, w.fields());
    // Expansion leaves the rasters to the image's shared pages.
    let expanded = network.expand(&image).unwrap();
    let fields = schema.decode_binary(&expanded).unwrap().0;
    for path in crate::physics::rasters::PATHS {
        assert!(fields[path].data.is_empty());
    }
}

#[test]
fn gr2_cone_motion_survives_scene_network_and_checkpoint_round_trips() {
    let (track, car) = source();
    for style in 0..4 {
        let mut w = construct(&track, &car, 2);
        let mut cone = object(174, [100., 0., 100.]);
        cone.raw[1] = style;
        crate::physics::gr2_cones::init(&mut cone);
        cone.set_vec(16, [0., 0., 1.]);
        w.objects = records([cone]);
        let template = w.clone();
        let schema = crate::recording::Schema::new(&w);
        let network = crate::lan::state::State::new(&w).unwrap();
        let mut car = w.cars[0].clone();
        car.state.set_vec(0x58, [100.6, 0.4, 100.]);
        car.state.set_vec(0x64, [-12., 0., 0.]);
        objects::car_dispatch(&mut car, &mut w);
        assert!(w.objects[6].vec(36).iter().any(|&v| v != 0.));
        let before = w.objects[6].vec(4);
        crate::physics::gr2_cones::update(&mut w);
        assert_ne!(before, w.objects[6].vec(4));
        let scene = crate::session::scene::Scene::from_records(w.objects.iter(), &w.pits, 0, 0);
        scene.validate(0, 0).unwrap();
        assert_eq!(scene.objects[0].kind, 174);
        assert_ne!(scene.objects[0].axis[1], 0.);
        assert_eq!(
            scene,
            crate::session::scene::Scene::from_objects(&w.objects, &w.pits, 0, 0)
        );
        assert_eq!(
            scene.objects[0].position,
            w.objects[6].vec(4).map(f64::from)
        );
        let image = network.capture(&w, &serde_json::Value::Null, None).unwrap();
        let complete = network.complete(&image).unwrap();
        assert_eq!(schema.decode_binary(&complete).unwrap().0, w.fields());
        let mut restored = persistence::restore_binary(&template, w.fields()).unwrap();
        same(&w, &restored);
        for _ in 0..300 {
            crate::physics::gr2_cones::update(&mut restored);
            crate::physics::gr2_cones::update(&mut w);
            same(&w, &restored);
        }
        assert_eq!(w.objects[6].raw[29], 0);
        w.objects[6].set(32, f32::NAN);
        assert!(persistence::restore_binary(&template, w.fields()).is_err());
    }
}
