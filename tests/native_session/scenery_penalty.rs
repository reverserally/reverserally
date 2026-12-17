use super::*;
use reverserally_game::{
    physics::scenery_penalty::SceneryPenalty,
    recording::{COMPATIBILITY, Reader, Schema, Writer},
};

fn fixture(mode: &str, slot: usize, penalty: Option<SceneryPenalty>) -> (Fixture, Session) {
    let f = Fixture::with_race_gates(true);
    // Add a real GR1 wall to the disposable track. All six grid records remain.
    let path = f.0.join("test.trk");
    let mut bytes = fs::read(&path).unwrap();
    const OBJECTS: usize = 8 + 12 + 65 * 2 + 2 + 4096;
    bytes[OBJECTS..OBJECTS + 2].copy_from_slice(&7u16.to_le_bytes());
    let wall = [1, 0, 0, 2, 88, 2, 0, 0]; // kind 1 at (512, 600), angle zero
    bytes.splice(OBJECTS + 2 + 6 * 8..OBJECTS + 2 + 6 * 8, wall);
    let length = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&length.to_le_bytes());
    if mode == "qualifying" {
        // Flying qualifying starts need an AI line that crosses the finish gate.
        let route = |z: u16| -> Vec<u8> {
            [[512, z], [700, z], [700, 700], [512, 700]]
                .into_iter()
                .flatten()
                .flat_map(u16::to_le_bytes)
                .collect()
        };
        let old = route(512);
        let at = bytes.windows(old.len()).position(|w| w == old).unwrap();
        bytes[at..at + old.len()].copy_from_slice(&route(400));
    }
    fs::write(path, bytes).unwrap();
    let mut options = json!({"roster":f.0.join("roster.json"),
        "track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),
        "settings_file":f.0.join("settings.json"),"no_scenery":true});
    if let Some(penalty) = penalty {
        options["qualifying_contact_penalty"] = json!(penalty);
    }
    match mode {
        "hotlap" => options["hotlap"] = json!(true),
        "qualifying" => options["qualifying"] = json!({"distance":"laps","length":3}),
        "race" => options["laps"] = json!(3),
        "practice" => {}
        _ => panic!("mode"),
    }
    let mut s = Session::new(&options, &f.0).unwrap();
    stage_contact(&mut s, slot);
    (f, s)
}

fn stage_contact(s: &mut Session, slot: usize) {
    let wall = s.world.objects[6].vec(4);
    let car = &mut s.world.cars[slot];
    let old = car.state.vec(0x58);
    let position = [wall[0], old[1], wall[2] - 1.];
    for i in 0..4 {
        let p = car.point(i);
        car.set_point(
            i,
            std::array::from_fn(|axis| p[axis] + position[axis] - old[axis]),
        );
    }
    car.state.set_vec(0x58, position);
    car.state.set_vec(0x64, [25., 0., 20.]);
}

fn speed(s: &Session, slot: usize) -> f64 {
    let [x, _, z] = s.world.cars[slot].state.vec(0x64);
    f64::from(x).hypot(f64::from(z))
}

#[test]
fn scenery_penalty_follows_the_collision_rule_for_human_and_ai_drivers() {
    use SceneryPenalty::{HumanOnly, Off, On};
    for (mode, preference, effective, penalized) in [
        ("qualifying", None, Off, [false, false]),
        ("qualifying", Some(HumanOnly), HumanOnly, [true, false]),
        ("qualifying", Some(On), On, [true, true]),
        ("hotlap", None, Off, [false, false]),
        ("hotlap", Some(HumanOnly), HumanOnly, [true, false]),
        ("hotlap", Some(On), On, [true, true]),
        ("race", Some(On), On, [false, false]),
        ("practice", Some(On), On, [false, false]),
    ] {
        for slot in [0, 1] {
            let (_f, mut s) = fixture(mode, slot, preference);
            assert_eq!(s.world.scenery_penalty, effective);
            let controls: serde_json::Map<String, Value> = s
                .world
                .ids
                .iter()
                .map(|id| (id.clone(), json!([0, 0, 0, 0])))
                .collect();
            request(&mut s, 1, "step", json!({"controls":[controls]})).unwrap();
            assert!(s.world.impact > 0., "{mode}, slot {slot}: no impact");
            assert_eq!(
                s.world.scenery_penalty_ticks[slot] > 0,
                penalized[slot],
                "{mode}, {effective:?}, slot {slot}"
            );
            assert_eq!(s.world.scenery_penalty_ticks[1 - slot], 0);
            if penalized[slot] {
                // The staged hit takes over half the car's condition, so it
                // earns the full penalty, at most one tick of it served.
                let ticks = s.world.scenery_penalty_ticks[slot];
                assert!(ticks >= 249, "{mode}, slot {slot}: {ticks}");
                assert!(speed(&s, slot) <= 15.);
                // A car stopped by its hit serves nothing until it is back
                // near the limit.
                s.world.cars[slot].state.set_vec(0x64, [0.; 3]);
                for tick in 2..12 {
                    request(&mut s, tick, "step", json!({"controls":[controls]})).unwrap();
                    assert!(speed(&s, slot) < 12., "{mode}, slot {slot}, tick {tick}");
                    assert_eq!(s.world.scenery_penalty_ticks[slot], ticks);
                }
            }
        }
    }
}

#[test]
fn scenery_penalty_preserves_full_world_through_checkpoint_recording_rewind_and_expiry() {
    for mode in ["hotlap", "qualifying"] {
        let (f, mut live) = fixture(mode, 0, Some(SceneryPenalty::HumanOnly));
        let ready = request(&mut live, 1, "init", json!({})).unwrap();
        let checkpoint = live.checkpoint().unwrap();
        assert!(
            Session::from_checkpoint(
                checkpoint.clone(),
                &json!({"qualifying_contact_penalty":"off"}),
            )
            .is_err()
        );
        let mut regenerated = Session::from_checkpoint(checkpoint.clone(), &json!({})).unwrap();
        let mut recorded = regenerated.clone();
        let schema = Schema::new(&live.world);
        let path = f.0.join(format!("{mode}.rrr"));
        let mut writer = Writer::new(
            &path,
            json!({"compatibility":COMPATIBILITY,"observation_schema":5,
                "schema":schema.value(),"checkpoint_hex":reverserally_game::assets::hex(&checkpoint.encode().unwrap()),"ready":ready,"metadata":{}}),
            schema.capture(&live.world, &Value::Null).unwrap(),
        )
        .unwrap();
        let controls: serde_json::Map<String, Value> = live
            .world
            .ids
            .iter()
            .enumerate()
            .map(|(i, id)| {
                (
                    id.clone(),
                    if i == 0 {
                        json!([1, 0, 0, 0])
                    } else {
                        json!([0, 0, 0, 0])
                    },
                )
            })
            .collect();
        let mut restored = None;
        let mut history = vec![0u8];
        let mut expiry = None;
        let mut tick = 0;
        while expiry.is_none_or(|end| tick < end + 5) {
            tick += 1;
            assert!(tick < 3000, "{mode}: penalty never expired");
            let result =
                request(&mut live, tick + 1, "step", json!({"controls":[controls]})).unwrap();
            request(
                &mut regenerated,
                tick,
                "step",
                json!({"controls":[controls]}),
            )
            .unwrap();
            request(
                &mut recorded,
                tick,
                "step",
                json!({"controls":[controls],
                "recorded":[result["events"][0]["decisions"]]}),
            )
            .unwrap();
            if let Some(s) = &mut restored {
                request(s, tick - 1, "step", json!({"controls":[controls]})).unwrap();
            }
            if [1, 50].contains(&tick) || expiry.is_some_and(|end| tick + 1 >= end) {
                reverserally_game::assert_same_fields!(live.world, regenerated.world);
                reverserally_game::assert_same_fields!(live.world, recorded.world);
                if let Some(s) = &restored {
                    reverserally_game::assert_same_fields!(live.world, s.world);
                }
            }
            writer
                .push_blocking(
                    tick,
                    schema.capture(&live.world, &Value::Null).unwrap(),
                    json!({"input":controls,"applied":result["events"][0]}),
                )
                .unwrap();
            let ticks = live.world.scenery_penalty_ticks[0];
            let previous = *history.last().unwrap();
            if tick == 1 {
                assert!(ticks >= 249, "{mode}: {ticks}");
                assert_eq!(live.world.scenery_penalty_ticks[1], 0);
                let saved = live.checkpoint().unwrap();
                let s = Session::from_checkpoint(saved.clone(), &json!({})).unwrap();
                reverserally_game::assert_same_fields!(live.world, s.world);
                restored = Some(s);
                // Valid checksums must not admit impossible timer values.
                let mut bad = saved;
                bad.world
                    .get_mut("/world/scenery_penalty_ticks")
                    .unwrap()
                    .data = vec![0xff, 0];
                let error = Session::from_checkpoint(bad, &json!({})).err().unwrap();
                assert!(
                    error.to_string().contains("Invalid saved scenery penalty"),
                    "{error:#}"
                );
            }
            if previous > 0 {
                assert!(speed(&live, 0) <= 15., "tick {tick}");
            }
            if tick > 1 {
                // Each tick serves at most one tick of the penalty.
                assert!(ticks == previous || ticks + 1 == previous, "tick {tick}");
            }
            if ticks == 0 && expiry.is_none() {
                expiry = Some(tick);
            }
            history.push(ticks);
        }
        let end = tick;
        let expiry = expiry.unwrap();
        writer.finish("completed").unwrap();
        let mut reader = Reader::open_verified(&path).unwrap();
        for tick in [end, 1, 50, expiry - 1, expiry] {
            reader.seek(tick).unwrap();
            let continued =
                Session::from_checkpoint(reader.continuation().unwrap(), &json!({})).unwrap();
            assert_eq!(
                schema.decode_binary(&reader.image).unwrap().0,
                continued.world.fields()
            );
            assert_eq!(
                continued.world.scenery_penalty_ticks[0],
                history[tick as usize]
            );
        }
        reader.seek(50).unwrap();
        let mut continued =
            Session::from_checkpoint(reader.continuation().unwrap(), &json!({})).unwrap();
        let remaining = vec![controls; end as usize - 50];
        for (id, batch) in remaining.chunks(999).enumerate() {
            request(
                &mut continued,
                id as u64 + 1,
                "step",
                json!({"controls":batch}),
            )
            .unwrap();
        }
        reverserally_game::assert_same_fields!(continued.world, live.world);
    }
}
