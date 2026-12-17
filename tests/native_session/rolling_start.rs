use super::*;
use reverserally_game::{recording::Schema, settings};

const GATES: usize = 8 + 12 + 65 * 2 + 2 + 4096 + 2 + 6 * 8 + 1;
const ROUTE_COUNT: usize = GATES + 1 + 16 + 1;

fn replace_route(bytes: &mut Vec<u8>, points: &[[u16; 2]]) {
    let old_count =
        u16::from_le_bytes(bytes[ROUTE_COUNT..ROUTE_COUNT + 2].try_into().unwrap()) as usize;
    let mut data = (points.len() as u16).to_le_bytes().to_vec();
    data.extend(points.iter().flatten().flat_map(|v| v.to_le_bytes()));
    bytes.splice(ROUTE_COUNT..ROUTE_COUNT + 2 + old_count * 4, data);
    let length = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&length.to_le_bytes());
}

pub(super) fn fixture(count: usize, reverse: bool) -> (Fixture, Value) {
    let f = Fixture::new();
    let mut bytes = fs::read(f.0.join("test.trk")).unwrap();
    let gates = GATES;
    assert_eq!(bytes[gates], 0);
    bytes[gates] = 2;
    bytes.splice(
        gates + 1..gates + 1,
        [500u16, 850, 500, 950, 500, 50, 500, 150]
            .into_iter()
            .flat_map(u16::to_le_bytes),
    );
    // GR1 driving expects points spaced roughly five metres apart.
    let corners = [[100i32, 100], [900, 100], [900, 900], [100, 900]];
    let points: Vec<_> = (0..200)
        .map(|i| {
            let a = corners[i / 50];
            let b = corners[(i / 50 + 1) % 4];
            std::array::from_fn(|axis| {
                (a[axis] + (b[axis] - a[axis]) * (i % 50) as i32 / 50) as u16
            })
        })
        .collect();
    replace_route(&mut bytes, &points);
    fs::write(f.0.join("test.trk"), bytes).unwrap();
    let options = grid_options(&f, count, reverse);
    (f, options)
}

fn grid_options(f: &Fixture, count: usize, reverse: bool) -> Value {
    let roster: Vec<_> = (0..count)
        .map(|i| {
            let mut entry = json!({"car":"test.car","car_index":0,"grid_slot":count-1-i});
            if i == count - 1 || i == 0 {
                entry["controller"] = json!("human");
                entry["input_slot"] = json!(usize::from(i != 0));
            } else {
                entry["controller"] = json!("ai");
                entry["skill"] = json!(100);
            }
            entry
        })
        .collect();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    settings::save_fields(
        &f.0.join("settings.json"),
        &[
            ("/game/rolling_start", json!(true)),
            ("/game/extended_starting_grid", json!(count > 6)),
        ],
    )
    .unwrap();
    json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),
        "palette":f.0.join("test.pal"),"no_scenery":true,"settings_file":f.0.join("settings.json"),
        "reverse_track":reverse})
}

#[test]
fn rolling_start_places_every_grid_rank_on_the_route_without_waves_or_rng_changes() {
    for count in [1, 6, 7, 24] {
        for reverse in [false, true] {
            let (f, mut options) = fixture(count, reverse);
            let session = Session::new(&options, &f.0).unwrap();
            let grid = session.world.start_grid.as_ref().unwrap();
            assert_eq!(grid.released, count);
            assert!(grid.countdown.is_none());
            assert!(grid.ghost.iter().all(|g| !g));
            assert!(grid.released_at.iter().all(|t| *t == Some(0)));
            let pole = &session.world.cars[count - 1];
            let finish_x = 500. * 255. / 1024.;
            let expected_x = finish_x + if reverse { 40. } else { -40. };
            assert!((f64::from(pole.state.get(0x58)) - expected_x).abs() < 1e-4);
            assert!((pole.state.get(0x60) - 100. * 255. / 1024.).abs() < 1e-4);
            assert_eq!(pole.state.get(0x94).is_sign_positive(), !reverse);
            for (i, car) in session.world.cars.iter().enumerate() {
                if session.world.skills[i].is_none() {
                    continue;
                }
                let cursor = car.state.u32(0x50) as usize;
                let line = &session.world.ai_racing;
                let a = line[(cursor + line.len() - 1) % line.len()];
                let b = line[cursor];
                let p = car.state.vec(0x58);
                let delta = [b[0] - a[0], b[2] - a[2]];
                let along = (p[0] - a[0]) * delta[0] + (p[2] - a[2]) * delta[1];
                assert!(
                    (-1e-4..=delta[0] * delta[0] + delta[1] * delta[1] + 1e-4).contains(&along)
                );
            }
            for pair in session.world.cars.windows(2) {
                let a = pair[0].state.vec(0x58);
                let b = pair[1].state.vec(0x58);
                assert!((a[0] - b[0]).hypot(a[2] - b[2]) > 4.47);
            }
            options["rolling_start"] = json!(false);
            let standing = Session::new(&options, &f.0).unwrap();
            let rng = |s: &Session| {
                s.world
                    .fields()
                    .into_iter()
                    .filter(|(key, _)| key.starts_with("/rng/"))
                    .collect::<std::collections::BTreeMap<_, _>>()
            };
            assert_eq!(rng(&session), rng(&standing));
            assert_ne!(
                persistence::fingerprint(&session.world).unwrap(),
                persistence::fingerprint(&standing.world).unwrap()
            );
            let restored =
                Session::from_checkpoint(session.checkpoint().unwrap(), &json!({})).unwrap();
            reverserally_game::assert_same_fields!(session.world, restored.world);
        }
    }
}

#[test]
fn rolling_start_speed_governors_keep_human_and_ai_cruising_clean_until_release() {
    for reverse in [false, true] {
        let (f, mut options) = fixture(3, reverse);
        fs::copy("assets/cars/RR/ReverseRally.car", f.0.join("test.car")).unwrap();
        let roster_path = f.0.join("roster.json");
        let mut roster: Value = serde_json::from_slice(&fs::read(&roster_path).unwrap()).unwrap();
        roster[2]["controller"] = json!("ai");
        roster[2]["skill"] = json!(100);
        roster[2].as_object_mut().unwrap().remove("input_slot");
        fs::write(roster_path, serde_json::to_vec(&roster).unwrap()).unwrap();
        options["palette"] = json!(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/palettes/RR/ReverseRally.pal")
        );
        let mut live = Session::new(&options, &f.0).unwrap();
        live.world.material.fill(1);
        for car in &mut live.world.cars {
            let forward = car.basis(2);
            car.state.set_vec(0x64, forward.map(|v| v * 18.));
            car.state.set(0xa0, 18.);
            car.state.set_u32(0xc, 0);
            car.state.raw[1] = 0;
        }
        let initial = live.checkpoint().unwrap();
        let mut regenerated = Session::from_checkpoint(initial.clone(), &json!({})).unwrap();
        let mut recorded = regenerated.clone();
        let controls: serde_json::Map<String, Value> = live
            .world
            .ids
            .iter()
            .enumerate()
            .map(|(i, id)| {
                (
                    id.clone(),
                    if live.world.skills[i].is_none() {
                        json!([1, 0, 0, 0])
                    } else {
                        json!([0, 0, 0, 0])
                    },
                )
            })
            .collect();
        let mut formation_ticks = 0;
        for tick in 1..=260 {
            let response =
                request(&mut live, tick, "step", json!({"controls":[controls]})).unwrap();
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
                json!({"controls":[controls],"recorded":[response["events"][0]["decisions"]]}),
            )
            .unwrap();
            reverserally_game::assert_same_fields!(live.world, regenerated.world);
            reverserally_game::assert_same_fields!(live.world, recorded.world);
            let rolling = live
                .world
                .start_grid
                .as_ref()
                .unwrap()
                .rolling
                .as_ref()
                .unwrap();
            if rolling.limited() {
                formation_ticks += 1;
                assert!(
                    live.world.material.iter().all(|&m| m == 1),
                    "formation rubber at {tick}, reverse={reverse}"
                );
                for car in &live.world.cars {
                    assert_eq!(
                        car.state.get(0xc0),
                        0.,
                        "formation slip at {tick}, reverse={reverse}"
                    );
                }
            }
        }
        assert!(formation_ticks >= 190);
        assert!(
            live.world
                .start_grid
                .as_ref()
                .unwrap()
                .rolling
                .as_ref()
                .unwrap()
                .released_at
                .is_some()
        );
        assert!(
            live.world.cars.iter().any(|car| {
                let [x, _, z] = car.state.vec(0x64);
                x.hypot(z) > 18.1
            }),
            "ordinary acceleration must resume after release"
        );
    }
}

#[test]
fn rolling_start_cap_release_and_complete_world_survive_recorded_steps_and_continuation() {
    use reverserally_game::recording::rewind::{Config, History};
    for reverse in [false, true] {
        for crossing in [0, 1, 23] {
            let (f, options) = fixture(24, reverse);
            let mut original = Session::new(&options, &f.0).unwrap();
            let pole = 23;
            // Let a human or AI at any grid rank reach the gate before the pole car.
            let direction = if reverse { -1. } else { 1. };
            for car in &mut original.world.cars {
                car.state.set_vec(0x64, [direction * 35., 0., 0.]);
            }
            let gate_car = original.world.cars[pole].clone();
            let old = gate_car.state.vec(0x58);
            let car = &mut original.world.cars[crossing];
            for offset in [0x58, 0x7c, 0x88, 0x94] {
                car.state.set_vec(offset, gate_car.state.vec(offset));
            }
            let new_x = 500. * 255. / 1024. - direction * 0.05;
            car.state.set(0x58, new_x);
            for i in 0..4 {
                let mut p = gate_car.point(i);
                p[0] += new_x - old[0];
                car.set_point(i, p);
            }
            let schema = Schema::new(&original.world);
            let initial = schema.capture(&original.world, &Value::Null).unwrap();
            let mut history = History::new(Config::seconds(5), 0, initial.clone()).unwrap();
            let checkpoint = original.checkpoint().unwrap();
            settings::save_fields(
                &f.0.join("settings.json"),
                &[("/game/rolling_start", json!(false))],
            )
            .unwrap();
            let mut restored = Session::from_checkpoint(checkpoint.clone(), &json!({})).unwrap();
            let mut recorded = Session::from_checkpoint(checkpoint.clone(), &json!({})).unwrap();
            assert!(Session::from_checkpoint(checkpoint, &json!({"rolling_start":false})).is_err());
            let controls: Value = original
                .world
                .ids
                .iter()
                .enumerate()
                .map(|(i, id)| {
                    (
                        id.clone(),
                        if original.world.skills[i].is_none() {
                            json!([1, 0, 0, 0])
                        } else {
                            json!([0, 0, 0, 0])
                        },
                    )
                })
                .collect();
            for id in 1..=4 {
                let result = request(
                    &mut original,
                    id,
                    "step",
                    json!({"controls":[controls.clone()]}),
                )
                .unwrap();
                request(
                    &mut restored,
                    id,
                    "step",
                    json!({"controls":[controls.clone()]}),
                )
                .unwrap();
                let decisions: Vec<_> = result["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|event| event["decisions"].clone())
                    .collect();
                request(
                    &mut recorded,
                    id,
                    "step",
                    json!({"controls":[controls.clone()],"recorded":decisions}),
                )
                .unwrap();
                reverserally_game::assert_same_fields!(original.world, restored.world);
                reverserally_game::assert_same_fields!(original.world, recorded.world);
                let image = schema.capture(&original.world, &Value::Null).unwrap();
                assert_eq!(
                    schema.decode(&image).unwrap().0,
                    persistence::capture(&original.world)
                );
                history.push(original.tick, image).unwrap();
                let rolling = original
                    .world
                    .start_grid
                    .as_ref()
                    .unwrap()
                    .rolling
                    .as_ref()
                    .unwrap();
                assert_eq!(rolling.released_at, Some(1));
                if id == 1 {
                    for car in &original.world.cars {
                        let speed = car
                            .state
                            .vec(0x64)
                            .into_iter()
                            .map(|v| f64::from(v).powi(2))
                            .sum::<f64>()
                            .sqrt();
                        assert!(speed <= 18., "speed {speed}");
                    }
                    let continued =
                        Session::from_checkpoint(original.checkpoint().unwrap(), &json!({}))
                            .unwrap();
                    reverserally_game::assert_same_fields!(original.world, continued.world);
                }
            }
            history.seek(0).unwrap();
            assert_eq!(history.image(), initial);
            history.seek(original.tick).unwrap();
            assert_eq!(
                history.image(),
                schema.capture(&original.world, &Value::Null).unwrap()
            );
            for car in &mut original.world.cars {
                car.state.set_vec(0x64, car.basis(2).map(|v| v * 35.));
            }
            request(&mut original, 5, "step", json!({"controls":[controls]})).unwrap();
            for i in [0, 1, pole] {
                let velocity = original.world.cars[i].state.vec(0x64);
                assert!(
                    velocity[0].hypot(velocity[2]) > 18.,
                    "release must lift the cap for humans and AI"
                );
            }
        }
    }
}

#[test]
fn rolling_start_is_ignored_for_hotlap_and_rejects_missing_routes_or_finish_crossings() {
    let (f, mut options) = fixture(1, false);
    options["hotlap"] = json!(true);
    let hotlap = Session::new(&options, &f.0).unwrap();
    assert!(hotlap.world.start_grid.is_none());
    assert!(!hotlap.metadata.launch_options.rolling_start);
    options["hotlap"] = json!(false);
    let path = f.0.join("test.trk");
    let original = fs::read(&path).unwrap();
    let mut bytes = original.clone();
    for (offset, value) in [(GATES + 11, 300u16), (GATES + 15, 350)] {
        bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }
    fs::write(&path, bytes).unwrap();
    assert!(
        Session::new(&options, &f.0)
            .err()
            .unwrap()
            .to_string()
            .contains("cross the finish checkpoint")
    );
    let mut bytes = original;
    replace_route(&mut bytes, &[]);
    fs::write(&path, bytes).unwrap();
    assert!(
        Session::new(&options, &f.0)
            .err()
            .unwrap()
            .to_string()
            .contains("requires an AI racing line")
    );
    options["rolling_start"] = json!(false);
    assert!(
        Session::new(&options, &f.0).is_ok(),
        "human-only standing starts must still allow missing routes"
    );
    options["rolling_start"] = json!(true);
    let empty = Fixture::new();
    options["track"] = json!(empty.0.join("test.trk"));
    assert!(
        Session::new(&options, &f.0)
            .err()
            .unwrap()
            .to_string()
            .contains("finish checkpoint")
    );
}

#[test]
fn rolling_start_falls_back_without_changing_the_standing_world() {
    for overlap in [false, true] {
        let (f, options) = fixture(24, false);
        let path = f.0.join("test.trk");
        let mut bytes = fs::read(&path).unwrap();
        if overlap {
            replace_route(
                &mut bytes,
                &[[100, 100], [900, 100], [900, 104], [100, 104]],
            );
        } else {
            for offset in [GATES + 9, GATES + 13] {
                bytes[offset..offset + 2].copy_from_slice(&150u16.to_le_bytes());
            }
            replace_route(
                &mut bytes,
                &[[100, 100], [200, 100], [200, 200], [100, 200]],
            );
        }
        fs::write(path, bytes).unwrap();
        let fallback = Session::new(&options, &f.0).unwrap();
        assert!(!fallback.metadata.launch_options.rolling_start);
        let grid = fallback.world.start_grid.as_ref().unwrap();
        assert!(grid.rolling.is_none());
        assert_eq!(grid.released, 6);
        assert!(grid.countdown.is_some());
        let mut standing_options = options;
        standing_options["rolling_start"] = json!(false);
        let standing = Session::new(&standing_options, &f.0).unwrap();
        reverserally_game::assert_same_fields!(
            fallback.world,
            standing.world,
            "overlap: {overlap}"
        );
        let restored =
            Session::from_checkpoint(fallback.checkpoint().unwrap(), &json!({})).unwrap();
        reverserally_game::assert_same_fields!(fallback.world, restored.world);
        assert!(
            settings::read(&f.0.join("settings.json"))
                .unwrap()
                .game
                .rolling_start
        );
    }
}

#[test]
fn rolling_start_driving_is_capped_before_release_and_restores_pending_state() {
    let (f, options) = fixture(24, false);
    let mut original = Session::new(&options, &f.0).unwrap();
    for car in &mut original.world.cars {
        car.state.set_vec(0x64, car.basis(2).map(|v| v * 35.));
    }
    let before: Vec<_> = original
        .world
        .cars
        .iter()
        .map(|c| c.state.vec(0x58))
        .collect();
    let controls: Value = original
        .world
        .ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            (
                id.clone(),
                if original.world.skills[i].is_none() {
                    json!([1, 0, 0, 0])
                } else {
                    json!([0, 0, 0, 0])
                },
            )
        })
        .collect();
    for id in 1..=3 {
        let mut restored =
            Session::from_checkpoint(original.checkpoint().unwrap(), &json!({})).unwrap();
        request(
            &mut original,
            id,
            "step",
            json!({"controls":[controls.clone()]}),
        )
        .unwrap();
        request(
            &mut restored,
            1,
            "step",
            json!({"controls":[controls.clone()]}),
        )
        .unwrap();
        reverserally_game::assert_same_fields!(original.world, restored.world);
        assert!(
            original
                .world
                .start_grid
                .as_ref()
                .unwrap()
                .rolling
                .as_ref()
                .unwrap()
                .limited()
        );
        for car in &original.world.cars {
            let speed = car
                .state
                .vec(0x64)
                .into_iter()
                .map(|v| f64::from(v).powi(2))
                .sum::<f64>()
                .sqrt();
            assert!(speed <= 18., "speed {speed}");
        }
    }
    for (car, before) in original.world.cars.iter().zip(before) {
        assert_ne!(car.state.vec(0x58), before);
    }
}

#[test]
fn rolling_start_places_gr2_normal_and_extended_grids_on_the_curved_centerline_both_ways() {
    use reverserally_game::physics::gr2_ai::Route;
    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    let path = assets.join("tracks/RR/Cadwell_Park.track");
    let mut track =
        reverserally_game::assets::track::Track::decode(&fs::read(&path).unwrap()).unwrap();
    for reverse in [false, true] {
        if reverse {
            track.reverse().unwrap();
        }
        let g = track.gr2.as_ref().unwrap();
        let route = Route::new(&g.racing, &g.racing_guidance).unwrap();
        for count in [6, 24] {
            let f = Fixture::new();
            let mut options = grid_options(&f, count, reverse);
            options["track"] = json!(path);
            let session = Session::new(&options, &f.0).unwrap();
            assert_eq!(session.world.extended_starting_grid, count > 6);
            let grid = session.world.start_grid.as_ref().unwrap();
            assert!(grid.rolling.as_ref().unwrap().limited());
            assert_eq!(grid.released, count);
            assert!(grid.countdown.is_none());
            assert!(grid.ghost.iter().all(|g| !g));
            for car in &session.world.cars {
                // Placement raises the body along the banked terrain normal.
                // Compare its ground anchor, rather than that raised center.
                let center = car.state.vec(0x58);
                let up = car.state.vec(0x88);
                let p: [f32; 3] =
                    std::array::from_fn(|axis| center[axis] - up[axis] * car.param(0x14));
                let forward = car.state.vec(0x94);
                let nearest = route
                    .samples
                    .iter()
                    .zip(route.samples.iter().cycle().skip(1))
                    .map(|(a, b)| {
                        let d = [b.position[0] - a.position[0], b.position[1] - a.position[1]];
                        let length = d[0].hypot(d[1]);
                        let t = (((p[0] - a.position[0]) * d[0] + (p[2] - a.position[1]) * d[1])
                            / length.powi(2))
                        .clamp(0., 1.);
                        let error = (p[0] - a.position[0] - t * d[0])
                            .hypot(p[2] - a.position[1] - t * d[1]);
                        (error, (forward[0] * d[0] + forward[2] * d[1]) / length)
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .unwrap();
                assert!(
                    nearest.0 < 0.001,
                    "Car must sit on the curved centerline: {nearest:?}"
                );
                assert!(
                    nearest.1 > 0.99,
                    "Car must face along its local curve: {nearest:?}"
                );
            }
            let restored =
                Session::from_checkpoint(session.checkpoint().unwrap(), &json!({})).unwrap();
            reverserally_game::assert_same_fields!(session.world, restored.world);
        }
    }
}

#[test]
fn qualifying_flying_and_alternating_grid_starts_restore_complete_world() {
    for reverse in [false, true] {
        for staggered in [false, true] {
            for count in [1, 6, 24] {
                let (f, mut options) = fixture(count, reverse);
                options["qualifying"] = json!({"distance":"laps", "length":1});
                settings::save_fields(
                    &f.0.join("settings.json"),
                    &[(
                        "/game/qualifying/start",
                        json!(if staggered { "staggered" } else { "flying" }),
                    )],
                )
                .unwrap();
                let mut session = Session::new(&options, &f.0).unwrap();
                assert!(session.world.hotlap);
                assert!(!session.metadata.launch_options.rolling_start);
                for (i, car) in session.world.cars.iter().enumerate() {
                    if staggered {
                        let start = &session.world.objects[(count - 1 - i) % 2];
                        assert_eq!(car.state.get(0x58), start.vec(4)[0]);
                        assert_eq!(car.state.get(0x60), start.vec(4)[2]);
                        assert!((car.basis(2)[0] - start.vec(16)[0]).abs() < 0.002);
                        assert!((car.basis(2)[2] - start.vec(16)[2]).abs() < 0.002);
                    } else {
                        assert_eq!(car.state.vec(0x58), session.world.cars[0].state.vec(0x58));
                    }
                }
                if !staggered {
                    assert!(session.world.start_grid.is_none());
                    // 100 m follows the route around the bend on this square.
                    let p = session.world.cars[0].state.vec(0x58);
                    let finish_x: f32 = 500. * 255. / 1024.;
                    let corner_x = if reverse { 900. } else { 100. } * 255. / 1024.;
                    let before_corner = 100. - (finish_x - corner_x).abs();
                    assert!((p[0] - corner_x).abs() < 1e-4);
                    assert!((p[2] - (100. * 255. / 1024. + before_corner)).abs() < 1e-4);
                }
                let mut restored =
                    Session::from_checkpoint(session.checkpoint().unwrap(), &json!({})).unwrap();
                reverserally_game::assert_same_fields!(&session.world, &restored.world);
                let controls: Value = session
                    .world
                    .ids
                    .iter()
                    .map(|id| (id.clone(), json!([0, 0, 0, 0])))
                    .collect();
                for id in 1..=3 {
                    request(
                        &mut session,
                        id,
                        "step",
                        json!({"controls":[controls.clone()]}),
                    )
                    .unwrap();
                    request(
                        &mut restored,
                        id,
                        "step",
                        json!({"controls":[controls.clone()]}),
                    )
                    .unwrap();
                    reverserally_game::assert_same_fields!(&session.world, &restored.world);
                }
                if staggered {
                    for tick in 4..=600 {
                        session.world.start_grid.as_mut().unwrap().observe(
                            tick,
                            &session.world.cars,
                            None,
                        );
                        let grid = session.world.start_grid.as_ref().unwrap();
                        for i in 0..count {
                            let release = (count - 1 - i) as u64 * 300;
                            assert_eq!(grid.released_at[i], (release <= tick).then_some(release));
                        }
                    }
                }
            }
        }
    }
}
