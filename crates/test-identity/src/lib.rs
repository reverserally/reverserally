//! Link-time identity symbols for standalone library unit-test executables.
//!
//! Shipped executables, tools and integration tests link `reverserally-game`
//! (`src/linked.rs`), which embeds the real normalized workspace fingerprint
//! and distribution inputs. Keeping unit-test executables independent of that
//! changing source hash lets untouched crates stay cached across edits.

#[unsafe(export_name = "reverserally_sources")]
static SOURCES: &str = concat!("unit-test/", env!("GAME_RUSTC"));
#[unsafe(export_name = "reverserally_identity")]
static IDENTITY: &str = concat!("unit-test/", env!("GAME_RUSTC"), "/", env!("GAME_TARGET"));
// Unit tests build no release.
#[unsafe(export_name = "reverserally_build_version")]
static BUILD_VERSION: &str = "0.0.0+test";
#[unsafe(export_name = "reverserally_git_sha")]
static GIT_SHA: &str = "0000000000000000000000000000000000000000";
#[unsafe(export_name = "reverserally_rustc")]
static RUSTC: &str = env!("GAME_RUSTC");
#[unsafe(export_name = "reverserally_target")]
static TARGET: &str = env!("GAME_TARGET");
#[unsafe(export_name = "reverserally_eos_config")]
static EOS_CONFIG: &[u8] = &[];
#[unsafe(export_name = "reverserally_update_feed")]
static UPDATE_FEED: Option<&str> = None;
// See reverserally_physics::test_mode.
#[unsafe(export_name = "reverserally_unit_test")]
static UNIT_TEST: bool = true;
