//! Session fixtures for this crate's tests.
pub use reverserally_core::test_fixture::*;

pub fn control_input_world(f: &Fixture) -> bevy::prelude::World {
    use clap::Parser;
    let game = reverserally_engine::settings::Game::default();
    let mut options = serde_json::json!({
        "roster": f.0.join("roster.json"),
        "track": f.0.join("test.trk"),
        "palette": f.0.join("test.pal"),
        "no_scenery": true,
        "hotlap": false,
        "laps": 50
    });
    options["ai_skill_assignment"] = serde_json::json!(f.skill_assignment(&game));
    let (bridge, ready) = reverserally_core::bridge::Bridge::start(&f.0, options).unwrap();
    let sim = reverserally_core::simulation::Simulation::new(
        bridge,
        ready,
        &f.0.join("input-source.rrr"),
        serde_json::json!({
            "points": reverserally_engine::settings::Points::default(),
            "recording": "rrr",
            "diagnostic_replay": true,
            "mode": "interactive"
        }),
        None,
        Some(50),
    )
    .unwrap();
    let mut world = render_test_world();
    let mut args = reverserally_core::Args::try_parse_from([
        "game",
        "--no-menu",
        "--no-scenery",
        "--sound-volume",
        "0",
    ])
    .unwrap();
    args.data_dir = Some(f.0.clone());
    args.preferences.game = game;
    args.preferences.game.rewind = false;
    args.preferences.game.debug_controls = false;
    args.preferences.effects.water.amount = 0.;
    crate::render::start(&mut world, sim, &args).unwrap();
    world
}
