use super::*;
use reverserally_game::session::{
    observation::MAX_PLAYERS,
    transport::{RaceContext, StepRequest},
};

fn session(fixture: &Fixture, extra: Value) -> anyhow::Result<Session> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    let roster = fixture.0.join("blue-flags-roster.json");
    fs::write(&roster, serde_json::to_vec(&json!([
        {"car":root.join("cars/RR/ReverseRally.car"),"car_index":0,"controller":"human","input_slot":0,"name":"Leader"},
        {"car":root.join("cars/RR/ReverseRally.car"),"car_index":0,"controller":"human","input_slot":1,"name":"Backmarker"}
    ])).unwrap()).unwrap();
    let mut options = json!({"roster":roster,
        "track":root.join("../fixtures/oval.trk"),"palette":root.join("palettes/RR/ReverseRally.pal"),
        "settings_file":fixture.0.join("settings.json"),"laps":5,"no_scenery":true,"seed":216});
    for (key, value) in extra.as_object().unwrap() {
        if value.is_null() {
            options.as_object_mut().unwrap().remove(key);
        } else {
            options[key] = value.clone();
        }
    }
    Session::new(&options, &fixture.0)
}

/// One idle tick with a human-only race's positions, returning its contacts.
fn step(session: &mut Session, completed: [u16; 2]) -> Vec<(usize, usize)> {
    let context = RaceContext {
        tick: session.tick,
        laps: 5,
        completed: completed.to_vec(),
        finished: vec![false; 2],
        progress_only: true,
        ..Default::default()
    };
    let batch = session
        .step_native(StepRequest {
            id: session.tick + 1,
            tick: session.tick,
            generation: 0,
            controls: &[[[0; 4]; MAX_PLAYERS]],
            race_context: Some(&context),
            recover: &[],
        })
        .unwrap();
    assert_eq!(
        batch.states[0].lapping[..2],
        [u32::from(session.world.blue_flagged(0, 1)) << 1, 0]
    );
    batch.events[0].contacts.clone()
}

/// Drop the backmarker onto the leader, sliding into it.
fn overlap(session: &mut Session) {
    // Keep the backmarker's own human binding.
    let binding = session.world.cars[1].state.raw[0x48..0x58].to_vec();
    session.world.cars[1] = session.world.cars[0].clone();
    session.world.cars[1].state.raw[0x48..0x58].copy_from_slice(&binding);
    let [x, y, z] = session.world.cars[0].state.vec(0x58);
    let car = &mut session.world.cars[1].state;
    car.set_vec(0x58, [x + 0.4, y, z]);
    car.set_vec(0x64, [-5., 0., 0.]);
}

#[test]
fn a_car_a_lap_ahead_passes_through_and_a_level_car_collides() {
    let f = Fixture::new();
    let mut lapped = session(&f, json!({"blue_flags":true})).unwrap();
    assert!(lapped.world.blue_flags.is_some() && lapped.metadata.launch_options.blue_flags);
    let mut level = session(&f, json!({"blue_flags":true})).unwrap();
    overlap(&mut lapped);
    overlap(&mut level);
    assert!(step(&mut lapped, [1, 0]).is_empty());
    assert!(lapped.world.blue_flagged(0, 1));
    assert!(!step(&mut level, [0, 0]).is_empty());
    assert!(!level.world.blue_flagged(0, 1));

    // The pair state is world state: a restored race keeps passing through,
    // and a resume cannot switch the rule off.
    let checkpoint = lapped.checkpoint().unwrap();
    assert!(Session::from_checkpoint(checkpoint.clone(), &json!({"blue_flags":false})).is_err());
    let mut restored = Session::from_checkpoint(checkpoint, &json!({})).unwrap();
    reverserally_game::assert_same_fields!(lapped.world, restored.world);
    // Unlapped while still overlapping: the pair stays apart until clear.
    for session in [&mut lapped, &mut restored] {
        assert!(step(session, [1, 1]).is_empty());
        assert!(session.world.blue_flagged(0, 1));
    }
    reverserally_game::assert_same_fields!(lapped.world, restored.world);
}

#[test]
fn blue_flags_follow_the_setting_offline_and_are_locked_on_for_multiplayer() {
    use reverserally_game::settings;
    let f = Fixture::new();
    assert!(session(&f, json!({})).unwrap().world.blue_flags.is_none());
    let path = f.0.join("settings.json");
    let mut config = settings::load(&path, true).unwrap();
    config.game.blue_flags = true;
    settings::save(&path, &config).unwrap();
    assert!(session(&f, json!({})).unwrap().world.blue_flags.is_some());
    assert!(
        session(&f, json!({"blue_flags":false}))
            .unwrap()
            .world
            .blue_flags
            .is_none()
    );
    // Only circuit races pass cars through each other.
    for extra in [json!({"laps":null}), json!({"hotlap":true})] {
        let Ok(s) = session(&f, extra.clone()) else {
            continue;
        };
        assert!(s.world.blue_flags.is_none(), "{extra}");
    }

    config.game.blue_flags = false;
    settings::save(&path, &config).unwrap();
    let network = session(&f, json!({"network_controllers":true})).unwrap();
    assert!(network.world.blue_flags.is_some() && network.metadata.launch_options.blue_flags);
    let Err(refused) = session(&f, json!({"network_controllers":true,"blue_flags":false})) else {
        panic!("a multiplayer race cannot switch blue flags off");
    };
    assert!(
        refused
            .to_string()
            .contains("Multiplayer races always use blue flags")
    );
}
