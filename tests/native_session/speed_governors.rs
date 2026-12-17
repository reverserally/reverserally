use super::*;

#[test]
fn speed_governors_keep_straight_cruise_clean_and_preserve_complete_recorded_worlds() {
    let f = Fixture::with_race_gates(true);
    fs::copy("assets/cars/RR/ReverseRally.car", f.0.join("test.car")).unwrap();
    // GR1 expects closely spaced racing points; keep its braking lookahead on
    // this straight rather than jumping across the fixture's four-point loop.
    let path = f.0.join("test.trk");
    let mut track = fs::read(&path).unwrap();
    const ROUTE: usize = 8 + 12 + 65 * 2 + 2 + 4096 + 2 + 6 * 8 + 2 + 16 + 1;
    let mut route = 48u16.to_le_bytes().to_vec();
    for [x, z, dx, dz] in [
        [512i32, 512, 1, 0],
        [704, 512, 0, 1],
        [704, 704, -1, 0],
        [512, 704, 0, -1],
    ] {
        for i in 0..12 {
            route.extend(((x + dx * i * 16) as u16).to_le_bytes());
            route.extend(((z + dz * i * 16) as u16).to_le_bytes());
        }
    }
    track.splice(ROUTE..ROUTE + 2 + 4 * 4, route);
    let size = track.len() as u32;
    track[4..8].copy_from_slice(&size.to_le_bytes());
    fs::write(path, track).unwrap();
    let palette =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/palettes/RR/ReverseRally.pal");
    let mut live = Session::new(
        &json!({"roster":f.0.join("roster.json"),
            "track":f.0.join("test.trk"),"palette":palette,
        "settings_file":f.0.join("settings.json"),"hotlap":true,"no_scenery":true,
            "qualifying_contact_penalty":"on"}),
        &f.0,
    )
    .unwrap();
    live.world.material.fill(1);
    live.world.scenery_penalty_ticks[0] = 199;
    let route_z = live.world.ai_racing[0][2];
    for (slot, car) in live.world.cars.iter_mut().enumerate() {
        let p = [132., 0., route_z - if slot == 0 { 6. } else { 0. }];
        let y = live.world.heightmap.height(p, false) + car.param(0x14);
        let position = [p[0], y, p[2]];
        car.state.set_vec(0x58, position);
        car.state.set_vec(0x7c, [0., 0., -1.]);
        car.state.set_vec(0x88, [0., 1., 0.]);
        car.state.set_vec(0x94, [1., 0., 0.]);
        let speed = if slot == 0 { 15. } else { 10. };
        car.state.set_vec(0x64, [speed, 0., 0.]);
        car.state.set_vec(0x70, [0.; 3]);
        car.state.set(0xa0, speed);
        car.state.set_u32(0xc, 0);
        car.state.raw[1] = 0;
        car.state.raw[2] = if slot == 0 { 0 } else { 2 };
        if slot == 1 {
            car.state.set_u32(0x50, 1);
        }
        for wheel in 0..4 {
            let local = car.wheel(wheel);
            let mut point = [position[0] + local[2], y + local[1], position[2] - local[0]];
            point[1] = live.world.heightmap.height(point, false);
            car.set_point(wheel, point);
            car.state.set(0xa4 + wheel * 4, 0.1);
        }
    }
    request(&mut live, 1, "init", json!({})).unwrap();
    let initial = live.checkpoint().unwrap();
    let mut regenerated = Session::from_checkpoint(initial, &json!({})).unwrap();
    let mut recorded = regenerated.clone();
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
    for tick in 1..=190 {
        let response =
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
            "recorded":[response["events"][0]["decisions"]]}),
        )
        .unwrap();
        reverserally_game::assert_same_fields!(live.world, regenerated.world);
        reverserally_game::assert_same_fields!(live.world, recorded.world);
        for (slot, car) in live.world.cars.iter().enumerate() {
            assert_eq!(
                car.state.get(0xc0),
                0.,
                "tick {tick}, slot {slot}, finished {}, drive {}, velocity {:?}, decisions {}",
                car.state.raw[2],
                car.state.get(0xa0),
                car.state.vec(0x64),
                response["events"][0]["decisions"]
            );
        }
        assert!(
            live.world.material.iter().all(|&m| m == 1),
            "unwanted rubber at tick {tick}"
        );
    }
    assert!(live.world.cars[0].state.get(0x58) > 158.);
    assert!(live.world.cars[1].state.get(0x58) > 148.);
}
