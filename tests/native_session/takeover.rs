use super::*;
use reverserally_game::{
    lan::{
        prediction::{Authority, PredictedRace, Prediction},
        state::State,
    },
    physics::{
        step,
        takeover::{AI, HUMAN, PAUSED},
    },
    recording::Schema,
    session::{
        observation::{Frame, MAX_PLAYERS},
        transport::{RaceContext, StepRequest},
    },
};

fn session(fixture: &Fixture) -> Session {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    fs::write(fixture.0.join("takeover-roster.json"), serde_json::to_vec(&json!([
        {"car":root.join("cars/RR/ReverseRally.car"),"car_index":0,"controller":"human","input_slot":0,"name":"Host"},
        {"car":root.join("cars/RR/ReverseRally.car"),"car_index":0,"controller":"human","input_slot":1,"name":"Guest"},
        {"car":root.join("cars/RR/ReverseRally.car"),"car_index":0,"controller":"human","input_slot":2,"name":"Replacement"}
    ])).unwrap()).unwrap();
    Session::new(&json!({"roster":fixture.0.join("takeover-roster.json"),
        "track":root.join("../fixtures/oval.trk"),"palette":root.join("palettes/RR/ReverseRally.pal"),
        "settings_file":fixture.0.join("settings.json"),"laps":5,"network_controllers":true,"extended_starting_grid":true,"no_scenery":true,"seed":216}), &fixture.0).unwrap()
}

fn context(session: &Session, modes: Vec<u8>) -> RaceContext {
    RaceContext {
        tick: session.tick,
        laps: session.world.laps,
        completed: vec![0; 3],
        controllers: modes,
        ..Default::default()
    }
}

struct Race;
impl PredictedRace for Race {
    fn context(&self, tick: u64) -> RaceContext {
        RaceContext {
            tick,
            laps: 5,
            completed: vec![0; 3],
            ..Default::default()
        }
    }
    fn observe(&mut self, _: u64, _: &Frame, _: &Frame) {}
}
fn factory(_: &[u8], _: &[String]) -> anyhow::Result<Box<dyn PredictedRace>> {
    Ok(Box::new(Race))
}

#[test]
fn finished_human_uses_track_ai_and_ignores_input_across_restore() {
    let f = Fixture::new();
    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    let roster = f.0.join("finishers.json");
    fs::write(
        &roster,
        serde_json::to_vec(&[0, 1].map(|i| {
            json!({
                "car": assets.join("cars/RR/ReverseRally.car"), "car_index": 1,
                "controller": "human", "input_slot": i
            })
        }))
        .unwrap(),
    )
    .unwrap();
    for (track, gr2) in [
        ("../fixtures/oval.trk", false),
        ("tracks/RR/Aragon.track", true),
    ] {
        let mut live = Session::new(
            &json!({"roster":roster,"track":assets.join(track),
            "palette":assets.join("palettes/RR/ReverseRally.pal"),"laps":3,"no_scenery":true}),
            &f.0,
        )
        .unwrap();
        let ids = live.world.ids.clone();
        let bindings = live.world.cars[0].state.raw[0x18..0x58].to_vec();
        let c = RaceContext {
            laps: 3,
            completed: vec![2, 1],
            finished: vec![true, true],
            dnf: vec![false, true],
            ..Default::default()
        };
        let keys = json!({(&ids[0]):[0,1,1,0], (&ids[1]):[1,0,0,0]});
        let neutral = json!({(&ids[0]):[0,0,0,0], (&ids[1]):[1,0,0,0]});
        let mut recorded = live.clone();
        let event = request(
            &mut live,
            1,
            "step",
            json!({"controls":[keys],"race_context":c}),
        )
        .unwrap();
        let decisions = &event["events"][0]["decisions"];
        assert_eq!(decisions[&ids[0]]["gr2_state"].is_object(), gr2);
        assert!(decisions[&ids[0]].is_object() && decisions[&ids[1]].is_null());
        request(
            &mut recorded,
            1,
            "step",
            json!({"controls":[neutral],"race_context":c,
            "recorded":[decisions]}),
        )
        .unwrap();
        reverserally_game::assert_same_fields!(live.world, recorded.world);
        assert_eq!(live.world.skills, vec![None, None]);
        assert_eq!(live.world.cars[0].state.raw[0x18..0x58], bindings);
        assert_eq!(live.world.cars[0].state.u16(0xd4), 2);
        assert_eq!(live.world.cars[0].state.raw[2], 2);
        assert_ne!(live.world.cars[1].state.raw[2], 2);
        assert_eq!(live.world.takeover.modes(), vec![HUMAN, HUMAN]);
        assert!(!live.world.takeover.0[0].assisted && !live.world.ghost(0));

        let mut restored =
            Session::from_checkpoint(live.checkpoint().unwrap(), &json!({})).unwrap();
        reverserally_game::assert_same_fields!(live.world, restored.world);
        let batch = json!({"controls":[keys,keys,keys]});
        request(&mut live, 2, "step", batch.clone()).unwrap();
        request(&mut restored, 1, "step", batch).unwrap();
        reverserally_game::assert_same_fields!(live.world, restored.world);
    }
}

#[test]
fn pause_takeover_replays_and_predicts_complete_world_without_transferring_identity() {
    let f = Fixture::new();
    let mut live = session(&f);
    let mut regenerated = live.clone();
    let mut recorded = live.clone();
    let identities = live.world.ids.clone();
    let bindings: Vec<_> = live
        .world
        .cars
        .iter()
        .map(|c| c.state.raw[0x18..0x58].to_vec())
        .collect();
    let schema = Schema::new(&live.world);
    let network = State::new(&live.world).unwrap();
    let roster = reverserally_game::recording::Roster::from_drivers(
        &live.checkpoint().unwrap().metadata.roster,
    )
    .unwrap();
    let mut prediction = Prediction::with_race(live.clone(), 1, b"", factory).unwrap();
    let mut controls = [[0; 4]; MAX_PLAYERS];
    controls[0] = [1, 0, 0, 0];
    controls[1] = [1, 0, 1, 0];
    let modes_at = |tick: u64| {
        if tick < 40 {
            vec![PAUSED, HUMAN, AI]
        } else if tick < 90 {
            vec![HUMAN, PAUSED, AI]
        } else if tick < 120 {
            vec![PAUSED, PAUSED, AI]
        } else {
            vec![HUMAN, HUMAN, AI]
        }
    };
    for tick in 0..160 {
        let modes = modes_at(tick);
        // Network, observation and persistence round trips cost far more than
        // a step, so they run where a controller mode changes and at the end.
        let changing =
            tick == 0 || tick == 159 || modes_at(tick - 1) != modes || modes_at(tick + 1) != modes;
        let context = context(&live, modes.clone());
        let batch = live
            .step_native(StepRequest {
                id: tick + 1,
                tick,
                generation: 0,
                controls: &[controls],
                race_context: Some(&context),
                recover: &[],
            })
            .unwrap();
        regenerated
            .step_native(StepRequest {
                id: tick + 1,
                tick,
                generation: 0,
                controls: &[controls],
                race_context: Some(&context),
                recover: &[],
            })
            .unwrap();
        reverserally_game::assert_same_fields!(live.world, regenerated.world);
        let event = batch.events[0].diagnostic();
        let response = recorded
            .step_diagnostic(
                StepRequest {
                    id: tick + 1,
                    tick,
                    generation: 0,
                    controls: &[controls],
                    race_context: Some(&context),
                    recover: &[],
                },
                Some(&[batch.events[0].decisions.clone()]),
            )
            .unwrap();
        assert_eq!(response.events[0].diagnostic(), event);
        reverserally_game::assert_same_fields!(live.world, recorded.world);
        assert_eq!(live.world.ids, identities);
        assert!(live.world.skills.iter().all(Option::is_none));
        for (car, binding) in live.world.cars.iter().zip(&bindings) {
            assert_eq!(&car.state.raw[0x18..0x58], binding);
        }
        assert_eq!(&batch.states[0].controllers[..3], modes);
        assert_eq!(
            Frame::parse(&session::frame(&live.world).unwrap(), &identities).unwrap(),
            batch.states[0]
        );
        let image = schema.capture(&live.world, &Value::Null).unwrap();
        if changing {
            assert_eq!(
                network
                    .complete(&network.capture(&live.world, &Value::Null, None).unwrap())
                    .unwrap(),
                image
            );
            assert_eq!(
                schema
                    .observe_cached(&image, &roster, tick + 1, 0)
                    .unwrap()
                    .frame,
                batch.states[0]
            );
            reverserally_game::assert_same_fields!(
                persistence::restore(&live.world, persistence::capture(&live.world)).unwrap(),
                live.world
            );
        }
        prediction
            .reconcile(
                &schema,
                &image,
                None,
                Authority {
                    tick: tick + 1,
                    acknowledged: tick,
                    controls: controls[..3].to_vec(),
                    racing: true,
                    start_lead: 0,
                },
            )
            .unwrap();
        // Pending human commands cannot drive a paused driver. Prediction must
        // follow the native controller from the newly restored full world.
        assert!(prediction.predict(tick + 1, controls[1]).unwrap());
        let mut expected = live.clone();
        let expected_context = context_for_prediction(&expected);
        expected
            .step_native(StepRequest {
                id: tick + 2,
                tick: tick + 1,
                generation: 0,
                controls: &[controls],
                race_context: Some(&expected_context),
                recover: &[],
            })
            .unwrap();
        reverserally_game::assert_same_fields!(prediction.world(), expected.world);
    }
    assert!(live.world.takeover.0.iter().all(|d| d.assisted));
    let resumed = Session::from_checkpoint(live.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(resumed.world, live.world);
}

fn context_for_prediction(session: &Session) -> RaceContext {
    context(session, session.world.takeover.modes())
}

#[test]
fn pause_ghost_disables_contacts_and_resume_waits_for_every_overlapping_car() {
    let f = Fixture::new();
    let mut s = session(&f);
    s.world.cars[1] = s.world.cars[0].clone();
    s.world.cars[2] = s.world.cars[0].clone();
    let mut contact = s.world.cars[1].state.vec(0x58);
    contact[0] += 0.4;
    s.world.cars[1].state.set_vec(0x58, contact);
    s.world.cars[1].state.set_vec(0x64, [-5., 0., 0.]);
    // Preserve distinct human bindings after moving the complete physical pose.
    let mut solid = s.world.clone();
    let contacts = step::advance_observed(&mut solid, &[[false; 4]; 3], None)
        .unwrap()
        .contacts;
    assert!(
        !contacts.is_empty(),
        "Fixture must contain real car contacts"
    );
    s.world
        .takeover
        .apply(&[PAUSED, PAUSED, PAUSED], 0)
        .unwrap();
    let events = step::advance_observed(&mut s.world, &[[false; 4]; 3], None).unwrap();
    assert!(events.contacts.is_empty());
    assert!(s.world.takeover.0.iter().all(|d| d.ghost));
    let tick = s.world.tick;
    s.world
        .takeover
        .apply(&[HUMAN, HUMAN, HUMAN], tick)
        .unwrap();
    s.world.takeover.observe(&s.world.cars);
    assert!(s.world.takeover.0.iter().all(|d| d.ghost));
    let changed: Vec<_> = s.world.takeover.0.iter().map(|d| d.changed_at).collect();
    s.world
        .takeover
        .apply(&[HUMAN, HUMAN, HUMAN], tick + 1)
        .unwrap();
    assert_eq!(
        changed,
        s.world
            .takeover
            .0
            .iter()
            .map(|d| d.changed_at)
            .collect::<Vec<_>>()
    );
    let pos = s.world.cars[0].state.vec(0x58);
    s.world.cars[1]
        .state
        .set_vec(0x58, [pos[0] + 20., pos[1], pos[2]]);
    s.world.takeover.observe(&s.world.cars);
    assert!(
        s.world.takeover.0[0].ghost,
        "The third car must still block restoration"
    );
    assert!(!s.world.takeover.0[1].ghost);
    s.world.cars[2]
        .state
        .set_vec(0x58, [pos[0] - 20., pos[1], pos[2]]);
    s.world.takeover.observe(&s.world.cars);
    assert!(s.world.takeover.0.iter().all(|d| !d.ghost));
}

#[test]
fn invalid_controller_context_rolls_back_complete_world_and_controller_state_is_bounded() {
    let f = Fixture::new();
    let mut s = session(&f);
    for modes in [vec![PAUSED], vec![0, 3, 0]] {
        let before = s.world.fields();
        let c = context(&s, modes);
        assert!(
            s.step_native(StepRequest {
                id: s.tick + 1,
                tick: s.tick,
                generation: 0,
                controls: &[[[0; 4]; MAX_PLAYERS]],
                race_context: Some(&c),
                recover: &[]
            })
            .is_err()
        );
        assert_eq!(s.world.fields(), before);
    }
    let bytes = s.world.takeover.state_bytes();
    for end in 0..bytes.len() {
        assert!(
            reverserally_game::physics::takeover::Takeover::from_state_bytes(&bytes[..end], 3, 0)
                .is_err()
        );
    }
    let mut invalid = bytes.clone();
    invalid[8] = 3;
    assert!(
        reverserally_game::physics::takeover::Takeover::from_state_bytes(&invalid, 3, 0).is_err()
    );
}

#[test]
fn pause_after_multiple_human_laps_keeps_native_progress_and_applies_reduced_pace() {
    let f = Fixture::new();
    let mut s = session(&f);
    for lap in 0..=3 {
        let mut c = context(&s, vec![if lap == 3 { PAUSED } else { HUMAN }, HUMAN, AI]);
        c.completed[0] = lap;
        if lap == 3 {
            let forward = s.world.cars[0].basis(2);
            s.world.cars[0]
                .state
                .set_vec(0x64, forward.map(|v| v * 25.));
        }
        let b = s
            .step_native(StepRequest {
                id: s.tick + 1,
                tick: s.tick,
                generation: 0,
                controls: &[[[0; 4]; MAX_PLAYERS]],
                race_context: Some(&c),
                recover: &[],
            })
            .unwrap();
        assert_eq!(s.world.cars[0].state.u16(0xd4), lap);
        if lap == 3 {
            assert!(
                b.events[0].decisions[0].as_ref().unwrap().action <= 0,
                "Takeover must brake above its speed ceiling"
            );
        }
    }
    assert_eq!(s.world.takeover.0[0].changed_at, 3);
    assert!(s.world.takeover.0[0].assisted);
}

#[test]
fn pause_and_resume_during_pit_service_preserve_service_and_full_world() {
    let f = Fixture::new();
    let _ = shared_pit_session(&f, 3, 1);
    let mut roster: Value =
        serde_json::from_slice(&fs::read(f.0.join("roster.json")).unwrap()).unwrap();
    for (i, row) in roster.as_array_mut().unwrap().iter_mut().enumerate() {
        row["controller"] = json!("human");
        row["input_slot"] = json!(i);
        row.as_object_mut().unwrap().remove("skill");
    }
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    let mut s=Session::new(&json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"settings_file":f.0.join("settings.json"),"laps":3,"extended_starting_grid":true,"network_controllers":true,"no_scenery":true}),&f.0).unwrap();
    let center = s.world.pits[0].vec(0x16c);
    for (i, car) in s.world.cars.iter_mut().enumerate() {
        car.state.set_vec(
            0x58,
            if i == 0 {
                [center[0], 1., center[2]]
            } else {
                [50. + i as f32 * 8., 1., 50.]
            },
        );
        car.state.raw[1] = 0;
        car.state.set_u16(0xe0, 3000);
        car.state.set_u16(0xde, 20000);
        car.state.set_u16(0xe2, 20000);
    }
    let mut paused = false;
    let mut during_pause = false;
    let mut resumed = false;
    let mut native = s.clone();
    let schema = Schema::new(&s.world);
    let wire = State::new(&s.world).unwrap();
    let mut previous = HUMAN;
    for tick in 0..240 {
        let service = s.world.pit_traffic.as_ref().unwrap().service(0).is_some();
        if service && !paused {
            paused = true;
        }
        let mode = if paused && tick < 100 { PAUSED } else { HUMAN };
        // Capture and restore round trips cost far more than a step, so they
        // run where the controller mode changes and at both ends.
        let changing = tick == 0 || tick == 239 || mode != previous;
        previous = mode;
        during_pause |= service && mode == PAUSED;
        resumed |= paused && mode == HUMAN;
        let c = context(&s, vec![mode, HUMAN, HUMAN]);
        for current in [&mut s, &mut native] {
            current
                .step_native(StepRequest {
                    id: tick + 1,
                    tick,
                    generation: 0,
                    controls: &[[[0; 4]; MAX_PLAYERS]],
                    race_context: Some(&c),
                    recover: &[],
                })
                .unwrap();
        }
        reverserally_game::assert_same_fields!(s.world, native.world);
        if changing {
            let image = schema.capture(&s.world, &Value::Null).unwrap();
            assert_eq!(
                wire.complete(&wire.capture(&s.world, &Value::Null, None).unwrap())
                    .unwrap(),
                image
            );
            reverserally_game::assert_same_fields!(
                persistence::restore(&s.world, persistence::capture(&s.world)).unwrap(),
                s.world
            );
        }
    }
    assert!(
        paused && during_pause && resumed,
        "Fixture must exercise both transitions during a real service"
    );
    assert!(
        s.world.cars[0].state.u16(0xe0) > 3000,
        "Fuel service must keep progressing across handoff"
    );
}
