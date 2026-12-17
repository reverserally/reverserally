//! Native integration suites share a single test executable.
#[cfg(feature = "graphics")]
mod native_addons;
mod native_assets;
mod native_foundations;
mod native_scenery;
mod native_session;
mod native_settings;

#[test]
fn linked_build_matches_the_executable() {
    let sources = format!("{}/{}", env!("GAME_SOURCE_ID"), env!("GAME_RUSTC"));
    let identity = format!("{sources}/{}", env!("GAME_TARGET"));
    assert_eq!(reverserally_game::release::SOURCES, sources);
    assert_eq!(reverserally_game::release::IDENTITY, identity);
    assert_eq!(reverserally_game::recording::COMPATIBILITY, identity);
    assert_eq!(
        reverserally_game::release::DEVELOPMENT,
        !env!("CARGO_PKG_VERSION_PRE").is_empty()
    );
    assert_eq!(
        reverserally_game::release::BUILD.to_string(),
        env!("CARGO_PKG_VERSION").split('-').next().unwrap()
    );
}
