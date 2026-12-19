// Thin entry point for `reverserally-game`: registers cross-crate presentation hooks,
// links the workspace build identity, and dispatches CLI / interactive modes.

// This executable's unit tests link the game, whose identity clears test
// mode, so they enable it before `main` and no test depends on which ran
// first. See reverserally_physics::test_mode.
#[cfg(test)]
#[used]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
#[cfg_attr(
    target_vendor = "apple",
    unsafe(link_section = "__DATA,__mod_init_func")
)]
#[cfg_attr(
    all(unix, not(target_vendor = "apple")),
    unsafe(link_section = ".init_array")
)]
static ENABLE_TEST_MODE: extern "C" fn() = {
    extern "C" fn enable() {
        reverserally_game::test_mode::enable();
    }
    enable
};

#[cfg(feature = "android-spike")]
mod android {
    #[cfg(test)]
    #[path = "tests.rs"]
    mod android_suite;
    #[cfg(any(target_os = "android", test))]
    #[path = "startup.rs"]
    mod startup;
    #[cfg(any(target_os = "android", test))]
    pub(crate) use reverserally_race_ui::android::*;
    #[cfg(target_os = "android")]
    pub(crate) use startup::launch;
}
#[cfg(all(test, feature = "graphics"))]
#[path = "../crates/core/src/addon_schemas/validate.rs"]
mod addon_schemas;
#[cfg(not(target_os = "android"))]
mod startup_error;

#[cfg(all(test, feature = "graphics"))]
pub(crate) use reverserally_core::seasons;
pub(crate) use reverserally_core::{
    Args, ExitStatus, catalog_export, data_folder, release_fixtures, run_session_with,
};
#[cfg(test)]
pub(crate) use reverserally_core::{
    CameraMode, args::parse_benchmark_cars, benchmark_setup, graphics, race,
};
#[cfg(feature = "graphics")]
pub(crate) use reverserally_core::{Mode, input, loading, quit, simulation};
#[cfg(all(feature = "graphics", not(target_os = "android")))]
mod preview_export;
#[cfg(feature = "graphics")]
mod ui_script;
#[cfg(all(test, feature = "graphics"))]
pub(crate) use reverserally_core::{
    benchmark, bridge, camera, car_lighting, cloud_material, custom_camera, free_camera,
    ground_material, headlights, multiplayer, particle_debug, particle_render,
    precipitation_material, prepare_session, preview, race_request, render_warmup, replay,
    session_options, simple_shadows, track, ui_theme, wave_start, window_state,
};

#[cfg(all(test, feature = "graphics"))]
pub(crate) use reverserally_audio::audio;
#[cfg(all(test, editor))]
pub(crate) use reverserally_editor::{car_editor_ui, editor_ui};
#[cfg(editor)]
pub(crate) use reverserally_editor::{editor, object_gallery};
#[cfg(feature = "graphics")]
pub(crate) use reverserally_menu::{menu, options};
#[cfg(all(test, feature = "graphics"))]
pub(crate) use reverserally_race_ui::controller_ui;
#[cfg(feature = "graphics")]
pub(crate) use reverserally_race_ui::race_ui;
#[cfg(all(test, feature = "graphics"))]
pub(crate) use reverserally_race_ui::{hud, replay_ui};
#[cfg(feature = "graphics")]
pub(crate) use reverserally_render::render;

const BUILD_VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "+", env!("GAME_GIT_REVISION"));

use anyhow::Result;
use clap::{CommandFactory, FromArgMatches};
use reverserally_game::paths;

/// Plugins the presentation crates configure but cannot depend on; see
/// `reverserally_core::hooks`.
#[cfg(feature = "graphics")]
pub(crate) const PRESENTATION: reverserally_core::hooks::Presentation =
    reverserally_core::hooks::Presentation {
        render: render::configure,
        options: options::configure,
        #[cfg(editor)]
        editor: Some(editor::configure),
        #[cfg(not(editor))]
        editor: None,
        ui_script: ui_script::configure,
    };

fn run(args: Args) -> Result<()> {
    #[cfg(all(feature = "graphics", not(target_os = "android")))]
    if let Some(path) = &args.previews {
        return preview_export::run(&args, path);
    }
    if args.print_data_dir {
        println!("{}", data_folder(&args)?);
        return Ok(());
    }
    if let Some(path) = &args.catalog {
        return catalog_export::write(&args, path);
    }
    if let Some(output) = &args.capture_release_fixtures {
        return release_fixtures::capture(&std::env::current_dir()?, output);
    }
    if args.object_gallery {
        #[cfg(editor)]
        return object_gallery::run(&args);
        #[cfg(not(editor))]
        anyhow::bail!("Object gallery requires desktop graphics");
    }
    run_session(args, None)
}

fn run_session(
    args: Args,
    #[cfg(feature = "graphics")] world: Option<&mut bevy::prelude::World>,
    #[cfg(not(feature = "graphics"))] _world: Option<()>,
) -> Result<()> {
    #[cfg(feature = "graphics")]
    if world.is_none()
        && args.mode != Mode::Headless
        && args.replay.is_none()
        && args.import_replay.is_none()
        && args.compare.is_empty()
        && args.asset_helper.is_none()
        && !args.list_cars
    {
        if args.opens_menu() && args.watch.is_none() {
            return menu::run(&args, &PRESENTATION);
        }
        return render::launch(&args, &PRESENTATION);
    }
    run_session_with(args, |sim, args| {
        #[cfg(feature = "graphics")]
        if let Some(world) = world {
            return render::start(world, sim, args);
        }
        #[cfg(feature = "graphics")]
        return render::run(sim, args, &PRESENTATION);
        #[cfg(not(feature = "graphics"))]
        {
            let _ = (sim, args);
            anyhow::bail!("Graphics disabled")
        }
    })
}

#[cfg(not(target_os = "android"))]
fn main() {
    let matches = Args::command().get_matches();
    // Finish or undo an earlier update before anything reads the installation.
    #[cfg(all(feature = "graphics", not(target_os = "android")))]
    match reverserally_game::updater::recover_at_startup(BUILD_VERSION) {
        Ok(true) => return,
        Ok(false) => (),
        Err(error) => eprintln!("Cannot finish the earlier update: {error:#}"),
    }
    let mut log_capture = None;
    let parsed = Args::from_arg_matches(&matches).map_err(anyhow::Error::from);
    let show_dialog = parsed.as_ref().is_ok_and(Args::error_dialog);
    // Only locates the startup-error log; `configured` reports these failures.
    let directory = parsed
        .as_ref()
        .ok()
        .and_then(|args| paths::data_directory(args.data_dir.as_deref()).ok());
    let mut configured = false;
    let result = parsed
        .and_then(|args| args.configured(&matches))
        .and_then(|args| {
            configured = true;
            if args.preferences.log_to_file && !args.settings_independent() && !args.automated() {
                log_capture = Some(reverserally_game::logging::LogCapture::start(
                    &paths::data_directory(args.data_dir.as_deref())?,
                    BUILD_VERSION,
                )?);
            }
            for line in &args.data_upgrades {
                eprintln!("{line}");
            }
            #[cfg(feature = "graphics")]
            let mut args = args;
            #[cfg(feature = "graphics")]
            if args.mode != Mode::Headless && !args.settings_independent() && args.catalog.is_none()
            {
                reverserally_game::graphics_plugins::initialize_windows_backend(
                    &mut args.preferences.graphics,
                    args.settings_file.as_deref(),
                )?;
            }
            let eos_main = reverserally_game::eos::initialize_main_thread();
            let result = run(args);
            drop(eos_main);
            // The menu staged an update and closed the window: swap and restart.
            #[cfg(all(feature = "graphics", not(target_os = "android")))]
            if result.is_ok()
                && let Err(error) = reverserally_game::updater::install_pending(BUILD_VERSION)
            {
                eprintln!("{error:#}");
            }
            result
        });
    if let Err(error) = result {
        if let Some(status) = error.downcast_ref::<ExitStatus>() {
            drop(log_capture);
            std::process::exit(status.0);
        }
        startup_error::report(
            &error,
            directory.as_deref().filter(|_| show_dialog && !configured),
            show_dialog,
        );
        drop(log_capture);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use reverserally_game::settings;
    use serde_json::json;
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    #[cfg(not(target_os = "android"))]
    fn automated_launches_keep_errors_on_the_console() {
        use super::*;
        let interactive = Args::try_parse_from(["game"]).unwrap();
        assert_eq!(interactive.error_dialog(), cfg!(feature = "graphics"));
        assert!(!interactive.automated());
        for (flags, automated) in [
            (vec!["--mode", "headless", "--ticks", "1"], true),
            (vec!["--mode", "scripted", "--scenario", "test.json"], true),
            (vec!["--car", "test.car", "--list-cars"], false),
            (vec!["--replay", "test.rrr"], false),
            (
                vec![
                    "--benchmark",
                    "1",
                    "--car",
                    "test.car",
                    "--track",
                    "test.trk",
                ],
                true,
            ),
            (
                vec!["--watch", "test.rrr", "--screenshot", "view.png"],
                true,
            ),
            // An add-on reads a race request's errors from its result file.
            #[cfg(feature = "graphics")]
            (vec!["--race", "race.json"], false),
        ] {
            let args = Args::try_parse_from(["game"].into_iter().chain(flags)).unwrap();
            assert!(!args.error_dialog(), "{args:?}");
            // Unattended runs keep output and fatal errors on the console.
            assert_eq!(args.automated(), automated, "{args:?}");
        }
    }

    #[test]
    fn outdated_lap_database_stops_menu_and_direct_session_startup() {
        use super::*;
        let directory = std::env::temp_dir().join(reverserally_game::profiles::new_id());
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join(reverserally_game::lap_database::FILE_NAME);
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection
            .execute_batch("CREATE TABLE laps (id INTEGER PRIMARY KEY)")
            .unwrap();
        drop(connection);
        let before = fs::read(&path).unwrap();
        for flags in [
            vec![],
            vec!["--track", "test.trk"],
            vec!["--mode", "headless", "--track", "test.trk"],
        ] {
            let matches = Args::command()
                .try_get_matches_from(
                    ["game", "--data-dir", directory.to_str().unwrap()]
                        .into_iter()
                        .chain(flags),
                )
                .unwrap();
            let result = Args::from_arg_matches(&matches)
                .unwrap()
                .configured(&matches);
            let error = result.expect_err("Outdated database must stop startup");
            assert!(format!("{error:#}").contains("is too old for this build"));
            assert!(error.to_string().contains(&path.display().to_string()));
        }
        assert_eq!(fs::read(&path).unwrap(), before);
        assert!(!directory.join("settings").exists());
        fs::remove_dir_all(directory).unwrap();
    }

    /// Copy the newest stored data folder, pointing its paths into the copy.
    fn release_fixture() -> PathBuf {
        fn copy(source: &std::path::Path, target: &std::path::Path, root: &str) {
            fs::create_dir_all(target).unwrap();
            for entry in fs::read_dir(source).unwrap() {
                let entry = entry.unwrap();
                let path = entry.path();
                let destination = target.join(entry.file_name());
                if entry.file_type().unwrap().is_dir() {
                    copy(&path, &destination, root);
                } else if path.extension().is_some_and(|e| e == "json") {
                    let text = fs::read_to_string(&path).unwrap();
                    fs::write(destination, text.replace("@ROOT@", root)).unwrap();
                } else {
                    fs::copy(&path, destination).unwrap();
                }
            }
        }
        let root = std::env::temp_dir().join(reverserally_game::profiles::new_id());
        let escaped = serde_json::to_string(&root.to_string_lossy()).unwrap();
        let fixtures = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures"));
        let newest = fs::read_dir(fixtures)
            .unwrap()
            .filter_map(|entry| {
                let name = entry.unwrap().file_name().into_string().ok()?;
                let version = name.strip_prefix("data-")?;
                Some((
                    reverserally_game::release::Version::parse(version).ok()?,
                    name,
                ))
            })
            .max()
            .unwrap()
            .1;
        copy(
            &fixtures.join(newest),
            &root,
            &escaped[1..escaped.len() - 1],
        );
        root
    }

    #[test]
    fn release_0_5_0_data_starts_and_newer_settings_stop_startup_unchanged() {
        use super::*;
        let root = release_fixture();
        let configured = || {
            let matches = Args::command()
                .try_get_matches_from(["game", "--data-dir", root.to_str().unwrap()])
                .unwrap();
            Args::from_arg_matches(&matches)
                .unwrap()
                .configured(&matches)
        };
        let args = configured().unwrap();
        assert!(args.preferences.check_for_updates);
        // Files a later release changed upgrade after their originals are copied.
        let count = |prefix: &str| {
            args.data_upgrades
                .iter()
                .filter(|line| line.starts_with(prefix))
                .count()
        };
        assert_eq!(
            count("Originals copied to "),
            usize::from(count("Upgraded ") > 0),
            "{:?}",
            args.data_upgrades
        );
        #[cfg(feature = "graphics")]
        {
            use reverserally_game::data_migration::{SEASON, SEASON_TEMPLATE};
            let read = |path: &std::path::Path| fs::read(path).unwrap();
            let season = fs::read_dir(root.join("seasons"))
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .find(|path| path.is_file())
                .unwrap();
            seasons::SavedSeason::read(&season).unwrap();
            (reverserally_core::VALIDATORS.season.unwrap())(SEASON.read(&read(&season)).unwrap())
                .unwrap();
            let template = fs::read_dir(root.join("seasons/templates"))
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path();
            (reverserally_core::VALIDATORS.template.unwrap())(
                SEASON_TEMPLATE.read(&read(&template)).unwrap(),
            )
            .unwrap();
        }

        let settings = root.join("settings/settings.json");
        let original = fs::read(&settings).unwrap();
        let written = settings::FORMAT.stamp();
        let newer = reverserally_game::release::Version {
            release: reverserally_game::release::Release::new(
                written.release.major,
                written.release.minor,
                written.release.patch + 1,
            ),
            development: true,
        };
        let mut document: serde_json::Value = serde_json::from_slice(&original).unwrap();
        document["schema_version"] = json!(newer);
        fs::write(&settings, serde_json::to_vec_pretty(&document).unwrap()).unwrap();
        let before = fs::read(&settings).unwrap();
        let message = format!("{:#}", configured().unwrap_err());
        assert!(message.contains("newer ReverseRally build"), "{message}");
        assert!(
            message.contains(&settings.display().to_string()),
            "{message}"
        );
        assert_eq!(fs::read(&settings).unwrap(), before);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn eos_runtime_defaults_follow_data_and_explicit_paths_follow_the_launch_directory() {
        use super::*;
        let root = std::env::temp_dir().join("rr-eos-path-selection");
        let args = Args::parse_from(["game", "--eos-host", "--data-dir", root.to_str().unwrap()]);
        let options = args.eos_options(&root.join("reports")).unwrap();
        let defaults = reverserally_game::eos::RuntimePaths::discover(&root).unwrap();
        assert_eq!(options.library, defaults.library);
        assert_eq!(options.config, defaults.config);
        assert_eq!(options.cache, root.join("eos/cache"));
        let args = Args::parse_from([
            "game",
            "--eos-config",
            "selected-config.json",
            "--eos-sdk-library",
            "selected-sdk",
            "--eos-cache",
            "selected-cache",
            "--data-dir",
            root.to_str().unwrap(),
        ]);
        let options = args.eos_options(&root.join("reports")).unwrap();
        assert_eq!(
            options.library,
            std::path::absolute("selected-sdk").unwrap()
        );
        assert_eq!(
            options.config,
            Some(std::path::absolute("selected-config.json").unwrap())
        );
        assert_eq!(
            options.cache,
            std::path::absolute("selected-cache").unwrap()
        );
    }

    #[test]
    fn eos_roles_select_multiplayer_and_reject_mixed_transports() {
        use super::*;
        let invitation = format!("rreos1://{}#{}", "1".repeat(32), "2".repeat(32));
        let host = Args::try_parse_from(["game", "--eos-host"]).unwrap();
        assert!(host.multiplayer_host());
        assert!(!host.multiplayer_join());
        assert!(
            !host
                .eos_options(std::path::Path::new("reports"))
                .unwrap()
                .p2p_log
        );
        for flags in [vec!["--eos-host"], vec!["--eos-join", &invitation]] {
            let logged =
                Args::try_parse_from(["game", "--eos-p2p-log"].into_iter().chain(flags)).unwrap();
            assert!(
                logged
                    .eos_options(std::path::Path::new("reports"))
                    .unwrap()
                    .p2p_log
            );
        }
        let lobby = Args::try_parse_from(["game", "--eos-host", "--eos-lobby"]).unwrap();
        assert!(lobby.multiplayer_host() && lobby.eos_lobby);
        let lobby_invite = format!(
            "rreos2://{}#{}#private-lobby",
            "1".repeat(32),
            "2".repeat(32)
        );
        #[cfg(feature = "graphics")]
        {
            assert!(
                Args::try_parse_from(["game", "--menu", "--eos-join", &lobby_invite])
                    .unwrap()
                    .opens_menu()
            );
            assert!(
                !Args::try_parse_from(["game", "--eos-join", &lobby_invite])
                    .unwrap()
                    .opens_menu()
            );
        }
        assert!(
            Args::try_parse_from(["game", "--eos-join", &lobby_invite])
                .unwrap()
                .eos_join
                .unwrap()
                .lobby
                .is_some()
        );
        let guest = Args::try_parse_from(["game", "--eos-join", &invitation]).unwrap();
        assert!(guest.multiplayer_join());
        assert!(!guest.multiplayer_host());
        for flags in [
            vec!["--eos-host", "--lan-host", "127.0.0.1:12900"],
            vec!["--eos-host", "--eos-join", &invitation],
            vec!["--eos-join", &invitation, "--lan-join", "127.0.0.1:12900"],
            vec!["--eos-invite-out", "invite.txt", "--eos-join", &invitation],
            vec!["--eos-lobby"],
            vec![
                "--eos-host",
                "--eos-lobby",
                "--eos-local-host",
                "127.0.0.1:12900",
            ],
        ] {
            assert!(Args::try_parse_from(std::iter::once("game").chain(flags)).is_err());
        }
    }
    #[test]
    fn benchmark_report_restores_snapshot_and_allows_settings_and_cli_overrides() {
        use super::*;
        let directory = std::env::temp_dir().join(reverserally_game::profiles::new_id());
        fs::create_dir(&directory).unwrap();
        let mut settings = settings::GameSettings::default();
        settings.graphics.render_fps = 90;
        settings.graphics.vsync = false;
        settings.graphics.shadow_mode = graphics::ShadowMode::Off;
        settings.graphics.terrain_filter = graphics::TerrainFilter::Smooth;
        settings.graphics.terrain_reconstruction = true;
        settings.graphics.outside_world = true;
        settings.game.rewind = false;
        settings.game.reverse_track = true;
        settings.game.seed = 17;
        settings.sound.volume = 0;
        let setup = benchmark_setup::Setup {
            settings,
            atmosphere: Some(graphics::Atmosphere::Rays),
            no_scenery: true,
            track: directory.join("track.trk"),
            car: directory.join("pack.car"),
            car_index: 3,
            primary_color: Some([1, 2, 3]),
            secondary_color: None,
            palette: directory.join("palette.pal"),
            sound_directories: vec![directory.join("sounds")],
            asset_root: Some(directory.clone()),
            cars: 8,
            human: true,
            seconds: 4,
            warmup_seconds: 8,
            skill: 95,
            uncapped: true,
        };
        let report = directory.join("source.json");
        let bytes = serde_json::to_vec(
            &json!({"schema":benchmark_setup::REPORT_SCHEMA,"setup":setup,
                "diagnostic_geometry": "x".repeat(5 * 1024 * 1024)}),
        )
        .unwrap();
        fs::write(&report, &bytes).unwrap();
        let configure = |flags: Vec<std::ffi::OsString>| -> Result<Args> {
            let mut tokens = vec![
                "game".into(),
                "--benchmark-from".into(),
                report.clone().into_os_string(),
                "--data-dir".into(),
                directory.clone().into_os_string(),
            ];
            tokens.extend(flags);
            let matches = Args::command().try_get_matches_from(tokens)?;
            Args::from_arg_matches(&matches)?.configured(&matches)
        };
        let restored = configure(vec![]).unwrap();
        assert!(restored.no_scenery);
        assert_eq!(restored.atmosphere, Some(graphics::Atmosphere::Rays));
        assert!(!configure(vec!["--scenery".into()]).unwrap().no_scenery);
        assert_eq!(restored.car_index, Some(3));
        assert_eq!(restored.seed, Some(17));
        assert_eq!(restored.render_fps, 90);
        assert_eq!(restored.terrain_filter, graphics::TerrainFilter::Smooth);
        assert!(restored.terrain_reconstruction);
        assert!(restored.graphics_settings().outside_world);
        let overridden = configure(vec![
            "--atmosphere=cinematic".into(),
            "--terrain-filter".into(),
            "textured".into(),
            "--terrain-reconstruction=false".into(),
            "--outside-world=false".into(),
        ])
        .unwrap();
        assert_eq!(overridden.terrain_filter, graphics::TerrainFilter::Textured);
        assert_eq!(overridden.atmosphere, Some(graphics::Atmosphere::Cinematic));
        assert!(!overridden.terrain_reconstruction);
        assert!(!overridden.outside_world);
        assert!(
            !restored.vsync,
            "Captured settings override the new default"
        );
        assert!(configure(vec!["--vsync".into()]).unwrap().vsync);
        assert!(
            restored.benchmark_uncapped
                && restored.shadow_mode == graphics::ShadowMode::Off
                && restored.reverse_track
        );
        assert!(!restored.preferences.game.rewind);
        assert!(restored.benchmark_human);
        assert!(!directory.join("settings/settings.json").exists());
        let capped = configure(vec![
            "--vsync=false".into(),
            "--benchmark-capped".into(),
            "--benchmark-human=false".into(),
            "--car-name".into(),
            "Truck".into(),
            "--shadow-mode".into(),
            "full".into(),
            "--render-fps".into(),
            "60".into(),
        ])
        .unwrap();
        assert!(!capped.benchmark_uncapped && capped.shadow_mode == graphics::ShadowMode::Full);
        assert!(!capped.benchmark_human);
        assert!(!capped.vsync);
        assert_eq!(capped.car_index, None);
        assert_eq!(capped.car_name.as_deref(), Some("Truck"));
        assert_eq!(capped.render_fps, 60);
        let replacement = directory.join("replacement.json");
        let mut replacement_settings = settings::GameSettings::default();
        replacement_settings.graphics.render_fps = 120;
        replacement_settings.game.recovery = false;
        replacement_settings.consumables.fuel_use = 0;
        fs::write(
            &replacement,
            serde_json::to_vec(&replacement_settings).unwrap(),
        )
        .unwrap();
        let changed = configure(vec![
            "--settings".into(),
            replacement.into_os_string(),
            "--render-fps".into(),
            "70".into(),
            "--car".into(),
            directory.join("new.car").into_os_string(),
        ])
        .unwrap();
        assert_eq!(changed.render_fps, 70);
        assert!(!changed.reverse_track && !changed.preferences.game.recovery);
        assert_eq!(changed.preferences.consumables.fuel_use, 0);
        assert_eq!(changed.car_index, None);
        assert_eq!(changed.benchmark, Some(8));
        assert_eq!(fs::read(&report).unwrap(), bytes);
        for invalid in [
            json!({"schema":1,"setup":setup}),
            json!({"schema":2,"setup":setup}),
            json!({"schema":benchmark_setup::REPORT_SCHEMA}),
            json!({"schema":benchmark_setup::REPORT_SCHEMA,"setup":{}}),
        ] {
            fs::write(&report, serde_json::to_vec(&invalid).unwrap()).unwrap();
            assert!(configure(vec![]).is_err());
        }
        fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn benchmark_cli_requires_assets_and_rejects_incompatible_runs() {
        use super::*;
        for cars in ["1", "2", "6", "8", "12", "24"] {
            let args = Args::try_parse_from([
                "game",
                "--benchmark",
                cars,
                "--track",
                "course.trk",
                "--car",
                "cars.car",
            ])
            .unwrap();
            assert_eq!(args.benchmark, Some(cars.parse().unwrap()));
            assert_eq!(args.benchmark_seconds, 60);
            assert_eq!(args.benchmark_warmup, 10);
            assert!(!args.benchmark_human);
            for (flag, human) in [
                ("--benchmark-human", true),
                ("--benchmark-human=false", false),
            ] {
                let args = Args::try_parse_from([
                    "game",
                    "--benchmark",
                    cars,
                    "--track",
                    "course.trk",
                    "--car",
                    "cars.car",
                    flag,
                ])
                .unwrap();
                assert_eq!(args.benchmark_human, human);
            }
        }
        for flags in [
            vec!["--benchmark", "25"],
            vec!["--laps", "3"],
            vec!["--ticks", "100"],
            vec!["--record", "run.rrr"],
            vec!["--benchmark-seconds", "0"],
            vec!["--benchmark-warmup", "0"],
            vec!["--benchmark-skill", "201"],
        ] {
            let mut args = vec![
                "game",
                "--benchmark",
                "6",
                "--track",
                "course.trk",
                "--car",
                "cars.car",
            ];
            args.extend(flags);
            assert!(Args::try_parse_from(args).is_err());
        }
        assert!(Args::try_parse_from(["game", "--benchmark", "6"]).is_err());
        for count in ["0", "25", "256", "-1", "no"] {
            assert!(parse_benchmark_cars(count).is_err());
        }
        assert!(Args::try_parse_from(["game", "--benchmark-seconds", "10"]).is_err());
        assert!(Args::try_parse_from(["game", "--benchmark-human"]).is_err());
        assert!(Args::try_parse_from(["game", "--menu", "--benchmark-human"]).is_err());
    }
    use super::*;
    #[test]
    fn saved_sound_pack_is_relative_to_settings_and_cli_overrides_it() {
        let dir = std::env::temp_dir().join(format!(
            "sound-pack-cli-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("settings.json");
        let mut config = settings::load(&path, true).unwrap();
        config.sound.pack = Some("sounds/custom".into());
        settings::save(&path, &config).unwrap();
        let configured = |extra: &[&str]| {
            use clap::{CommandFactory, FromArgMatches};
            let matches = Args::command()
                .try_get_matches_from(
                    // Its own data directory: other tests create lap storage
                    // in the default one while this one validates it.
                    [
                        "game",
                        "--settings",
                        path.to_str().unwrap(),
                        "--data-dir",
                        dir.to_str().unwrap(),
                    ]
                    .into_iter()
                    .chain(extra.iter().copied()),
                )
                .unwrap();
            Args::from_arg_matches(&matches)
                .unwrap()
                .configured(&matches)
                .unwrap()
        };
        let saved = configured(&[]);
        assert_eq!(
            saved.sound_directories(),
            [dir.canonicalize().unwrap().join("sounds/custom")]
        );
        let cli = configured(&["--sounds-dir", "other-pack"]);
        assert_eq!(cli.sounds_dir, PathBuf::from("other-pack"));
        assert!(
            dir.join(reverserally_game::data_migration::MARKER)
                .is_file()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn saved_preferences_cli_overrides_and_checkpoint_options_are_distinct() {
        let dir = std::env::temp_dir().join(format!(
            "settings-cli-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("settings.json");
        let mut config = settings::load(&path, true).unwrap();
        config.window.resolution = [3840, 2160];
        config.graphics.shadow_map_size = 4096;
        config.graphics.anisotropy = 8;
        config.graphics.antialiasing = reverserally_game::settings::Antialiasing::Msaa8;
        config.graphics.render_fps = 60;
        config.graphics.shadow_mode = reverserally_game::settings::ShadowMode::Off;
        config.graphics.car_shading = graphics::CarShading::Smooth;
        config.graphics.palette = Some("palettes/Night.pal".into());
        config.sound.volume = 13;
        config.sound.engine_volume = 21;
        config.sound.ai_volume = 65;
        config.sound.skid_volume = 32;
        config.sound.effects_volume = 43;
        config.sound.rain_volume = 54;
        config.camera.mode = CameraMode::Track;
        config.camera.dynamic_zoom = true;
        config.camera.dynamic_pan = true;
        config.camera.rotation = 77;
        config.game.seed = 14;
        config.game.start_index = 2;
        settings::save(&path, &config).unwrap();
        let before = fs::read(&path).unwrap();
        // A data folder of its own: startup reads and upgrades whatever data it holds.
        let data = dir.join("data");
        let shipped = paths::executable_directory().unwrap().join("assets");
        let configured = |flags: &[&str]| {
            let mut args = vec![
                "game".to_string(),
                "--settings".to_string(),
                path.display().to_string(),
            ];
            if !flags.contains(&"--data-dir") {
                args.extend(["--data-dir".into(), data.display().to_string()]);
            }
            args.extend(flags.iter().map(|s| s.to_string()));
            let matches = Args::command().try_get_matches_from(args).unwrap();
            Args::from_arg_matches(&matches)
                .unwrap()
                .configured(&matches)
                .unwrap()
        };
        let defaults = configured(&["--car", "test.car", "--track", "test.trk"]);
        assert_eq!(
            defaults.palette,
            Some(dir.canonicalize().unwrap().join("palettes/Night.pal"))
        );
        assert_eq!(
            configured(&["--palette", "override.pal"]).palette,
            Some(PathBuf::from("override.pal"))
        );
        assert_eq!(defaults.cars_dir, data.join("assets/cars"));
        assert_eq!(defaults.additional_cars_dirs, [shipped.join("cars")]);
        assert_eq!(defaults.tracks_dir, data.join("assets/tracks"));
        assert_eq!(defaults.additional_tracks_dirs, [shipped.join("tracks")]);
        let folders = configured(&[
            "--cars-dir",
            "custom-cars",
            "--tracks-dir",
            "custom-tracks",
            "--sounds-dir",
            "custom-sounds",
        ]);
        assert_eq!(
            folders.additional_cars_dirs,
            [data.join("assets/cars"), shipped.join("cars")]
        );
        assert_eq!(
            folders.additional_tracks_dirs,
            [data.join("assets/tracks"), shipped.join("tracks")]
        );
        assert_eq!(
            folders.additional_sounds_dirs,
            [data.join("assets/sounds/RR"), shipped.join("sounds/RR")]
        );
        assert_eq!(defaults.window_size, [3840, 2160]);
        assert_eq!(defaults.shadow_map_size, 4096);
        assert_eq!(defaults.car_shading, graphics::CarShading::Smooth);
        assert_eq!(defaults.anisotropy, 8);
        assert_eq!(
            defaults.antialiasing,
            reverserally_game::settings::Antialiasing::Msaa8
        );
        assert_eq!(defaults.sound_volume, 13);
        assert_eq!(defaults.preferences.sound.engine_volume, 21);
        assert_eq!(defaults.preferences.sound.ai_volume, 65);
        assert_eq!(defaults.preferences.sound.skid_volume, 32);
        assert_eq!(defaults.preferences.sound.effects_volume, 43);
        assert_eq!(defaults.preferences.sound.rain_volume, 54);
        assert_eq!(defaults.sounds_dir, data.join("assets/sounds/RR"));
        assert_eq!(defaults.additional_sounds_dirs, [shipped.join("sounds/RR")]);
        assert_eq!(defaults.seed, Some(14));
        assert_eq!(defaults.start_index, Some(2));
        let benchmark = configured(&[
            "--benchmark",
            "24",
            "--car",
            "test.car",
            "--track",
            "test.trk",
        ]);
        assert_eq!(benchmark.start_index, None);
        assert!(
            defaults.match_track_camera
                && defaults.camera_rotation == 77
                && defaults.dynamic_pan
                && defaults.dynamic_zoom
                && !defaults.no_scenery
                && defaults.shadow_mode == graphics::ShadowMode::Off
        );
        let overridden = configured(&[
            "--car-shading",
            "classic",
            "--car",
            "test.car",
            "--track",
            "test.trk",
            "--antialiasing",
            "msaa4",
            "--render-fps",
            "165",
            "--window-size",
            "1600",
            "900",
            "--sound-volume",
            "50",
            "--shadow-mode",
            "full",
            "--no-scenery",
            "--no-dynamic-zoom",
            "--no-dynamic-pan",
            "--camera-rotation",
            "270",
            "--camera",
            "custom",
            "--seed",
            "11",
            "--start-index",
            "0",
        ]);
        assert_eq!(
            overridden.antialiasing,
            reverserally_game::settings::Antialiasing::Msaa4
        );
        assert_eq!(overridden.render_fps, 165);
        assert_eq!(overridden.car_shading, graphics::CarShading::Classic);
        assert_eq!(overridden.window_size, [1600, 900]);
        assert_eq!(overridden.preferences.window.resolution, [1600, 900]);
        assert_eq!(overridden.sound_volume, 50);
        assert_eq!(overridden.seed, Some(11));
        assert_eq!(overridden.start_index, Some(0));
        assert_eq!(overridden.camera_mode(), CameraMode::Custom);
        assert_eq!(overridden.camera_rotation, 270);
        assert!(!overridden.match_track_camera);
        assert!(
            !overridden.dynamic_pan
                && !overridden.dynamic_zoom
                && overridden.no_scenery
                && overridden.shadow_mode == graphics::ShadowMode::Full
        );
        let resumed = configured(&["--resume-checkpoint", "save.json"]);
        assert!(
            resumed.seed.is_none() && resumed.start_index.is_none() && resumed.palette.is_none()
        );
        assert_eq!(fs::read(&path).unwrap(), before);
        let custom = configured(&[
            "--antialiasing",
            "msaa2",
            "--shadow-map-size",
            "1024",
            "--anisotropy",
            "16",
            "--shadow-mode",
            "full",
        ]);
        let selected = custom.graphics_settings();
        assert_eq!(
            selected.antialiasing,
            reverserally_game::settings::Antialiasing::Msaa2
        );
        let fxaa = configured(&["--antialiasing", "fxaa"]).graphics_settings();
        assert_eq!(fxaa.antialiasing, graphics::Antialiasing::Fxaa);
        assert_eq!(fxaa.msaa_samples, 1);
        assert_eq!(selected.shadow_map_size, 1024);
        assert_eq!(selected.anisotropy, 16);
        assert_eq!(selected.shadow_mode, graphics::ShadowMode::Full);
        let explicit_defaults = configured(&[
            "--antialiasing",
            "msaa4",
            "--shadow-map-size",
            "2048",
            "--anisotropy",
            "4",
        ]);
        assert_eq!(
            (
                explicit_defaults.antialiasing,
                explicit_defaults.shadow_map_size,
                explicit_defaults.anisotropy
            ),
            (graphics::Antialiasing::Msaa4, 2048, 4)
        );
        assert_eq!(fs::read(&path).unwrap(), before);
        config.assets.root = Some("external".into());
        settings::save(&path, &config).unwrap();
        if std::env::var_os("REVERSERALLY_EXTERNAL_ASSETS").is_none() {
            let external = configured(&[]);
            assert_eq!(external.cars_dir, data.join("assets/cars"));
            assert_eq!(external.tracks_dir, data.join("assets/tracks"));
            assert_eq!(
                external.additional_cars_dirs,
                [dir.canonicalize().unwrap().join("external/cars")]
            );
            assert_eq!(
                external.additional_tracks_dirs,
                [dir.canonicalize().unwrap().join("external/tracks")]
            );
            assert_eq!(
                external.sound_directories(),
                [
                    data.join("assets/sounds/RR"),
                    dir.canonicalize().unwrap().join("external/sounds/RR"),
                    shipped.join("sounds/RR"),
                ]
            );
            let runtime = dir.join("runtime-data");
            let custom = configured(&["--data-dir", runtime.to_str().unwrap()]);
            assert_eq!(custom.data_dir.as_deref(), Some(runtime.as_path()));
            assert_eq!(custom.cars_dir, runtime.join("assets/cars"));
            assert_eq!(custom.tracks_dir, runtime.join("assets/tracks"));
            assert_eq!(custom.sounds_dir, runtime.join("assets/sounds/RR"));
            // An external collection never hides the shipped RR pack.
            assert_eq!(
                custom.additional_sounds_dirs,
                [
                    dir.canonicalize().unwrap().join("external/sounds/RR"),
                    shipped.join("sounds/RR"),
                ]
            );
            assert_eq!(
                custom.additional_cars_dirs,
                [dir.canonicalize().unwrap().join("external/cars")]
            );
        }
        fs::write(&path, b"invalid settings").unwrap();
        configured(&["--replay", "run"]);
        configured(&["--car", "test.car", "--list-cars"]);
        fs::remove_dir_all(&dir).unwrap();
    }
    #[cfg(feature = "graphics")]
    #[test]
    fn race_requests_refuse_other_sessions_and_unusable_result_paths() {
        use super::*;
        assert!(Args::try_parse_from(["game", "--race", "r.json", "--track", "t.trk"]).is_err());
        assert!(Args::try_parse_from(["game", "--result", "out.json"]).is_err());
        let dir = std::env::temp_dir().join(format!(
            "rr-race-args-{}",
            reverserally_game::profiles::new_id()
        ));
        fs::create_dir_all(&dir).unwrap();
        let existing = dir.join("result.json");
        fs::write(&existing, b"{}").unwrap();
        let race = dir.join("race.json");
        for (result, message) in [
            (existing.clone(), "already exists"),
            (dir.join("missing/result.json"), "does not exist"),
        ] {
            let matches = Args::command()
                .try_get_matches_from([
                    "game",
                    "--data-dir",
                    dir.to_str().unwrap(),
                    "--race",
                    race.to_str().unwrap(),
                    "--result",
                    result.to_str().unwrap(),
                ])
                .unwrap();
            let error = Args::from_arg_matches(&matches)
                .unwrap()
                .configured(&matches)
                .unwrap_err();
            assert!(format!("{error:#}").contains(message), "{error:#}");
        }
        assert_eq!(fs::read(&existing).unwrap(), b"{}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn catalog_lists_cars_and_tracks_with_the_identities_results_use() {
        use super::*;
        use reverserally_game::assets::{car, track::Track};
        assert!(Args::try_parse_from(["game", "--catalog", "c.json", "--track", "t.trk"]).is_err());
        let id = reverserally_game::profiles::new_id();
        let dir = std::env::temp_dir().join(format!("rr-catalog-{id}"));
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for (from, to) in [
            ("cars/RR/ReverseRally.car", "assets/cars"),
            ("tracks/RR/kaward.trk", "assets/tracks"),
        ] {
            fs::create_dir_all(dir.join(to)).unwrap();
            let from = root.join(from);
            fs::copy(&from, dir.join(to).join(from.file_name().unwrap())).unwrap();
        }
        let output = dir.join("catalog.json");
        let launch = || {
            let matches = Args::command()
                .try_get_matches_from([
                    "game",
                    "--data-dir",
                    dir.to_str().unwrap(),
                    "--catalog",
                    output.to_str().unwrap(),
                ])
                .unwrap();
            let args = Args::from_arg_matches(&matches)
                .unwrap()
                .configured(&matches)
                .unwrap();
            assert!(!args.error_dialog());
            run(args)
        };
        launch().unwrap();
        let catalog: serde_json::Value =
            serde_json::from_slice(&fs::read(&output).unwrap()).unwrap();
        #[cfg(feature = "graphics")]
        crate::addon_schemas::assert_valid("catalog.v1.json", &catalog);
        assert_eq!(catalog["schema"], 1);
        assert_eq!(catalog["game_version"], BUILD_VERSION);
        assert_eq!(
            catalog["data_dir"],
            reverserally_game::assets::display_path(&std::path::absolute(&dir).unwrap())
        );
        // Only this folder's files: an external collection may be listed too.
        let listed = |kind: &str| -> Vec<serde_json::Value> {
            catalog[kind]
                .as_array()
                .unwrap()
                .iter()
                .filter(|item| item["path"].as_str().unwrap().contains(&id))
                .cloned()
                .collect()
        };
        let pack =
            car::decode_pack(&fs::read(root.join("cars/RR/ReverseRally.car")).unwrap()).unwrap();
        let cars = listed("cars");
        assert_eq!(cars.len(), pack.len());
        for (listed, decoded) in cars.iter().zip(&pack) {
            assert_eq!(listed["name"], decoded.name);
            assert_eq!(
                listed["sha256"],
                reverserally_game::assets::sha256(&decoded.definition.raw)
            );
            assert!(listed["stats"].is_object(), "{listed}");
        }
        let tracks = listed("tracks");
        assert_eq!(tracks.len(), 1);
        let mut track =
            Track::decode(&fs::read(root.join("tracks/RR/kaward.trk")).unwrap()).unwrap();
        assert_eq!(tracks[0]["name"], "kaward");
        assert_eq!(tracks[0]["gr2"], false);
        assert_eq!(tracks[0]["lap_meters"], track.ai_track_length());
        assert_eq!(tracks[0]["course_sha256"]["forward"], track.course_sha256());
        track.reverse().unwrap();
        assert_eq!(tracks[0]["course_sha256"]["reverse"], track.course_sha256());
        // An existing catalog is never replaced.
        let error = format!("{:#}", launch().unwrap_err());
        assert!(error.contains("Cannot write catalog"), "{error}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn test_drive_needs_a_car_and_track_and_excludes_recordings_and_hosting() {
        let base = [
            "game",
            "--test-drive",
            "--car",
            "a.car",
            "--track",
            "b.track",
        ];
        let args = Args::try_parse_from(base).unwrap();
        assert!(args.test_drive);
        assert!(Args::try_parse_from([base.to_vec(), vec!["--hotlap"]].concat()).is_ok());
        assert!(Args::try_parse_from(["game", "--test-drive", "--car", "a.car"]).is_err());
        assert!(Args::try_parse_from(["game", "--test-drive", "--track", "b.track"]).is_err());
        for flags in [
            ["--record", "x.rrr"],
            ["--out", "dir"],
            ["--lan-host", "0.0.0.0:12900"],
        ] {
            assert!(
                Args::try_parse_from([base.to_vec(), flags.to_vec()].concat()).is_err(),
                "{flags:?}"
            );
        }
    }
    #[test]
    fn race_distances_are_exclusive_bounded_and_require_a_fresh_start() {
        let distances = ["--laps", "--minutes", "--kilometers"];
        for (index, flag) in distances.into_iter().enumerate() {
            for length in ["1", "999"] {
                let args = Args::try_parse_from(["game", flag, length]).unwrap();
                assert_eq!(
                    [args.laps, args.minutes, args.kilometers][index],
                    Some(length.parse().unwrap())
                );
            }
            for invalid in ["0", "1000", "-1", "1.5"] {
                assert!(
                    Args::try_parse_from(["game", flag, invalid]).is_err(),
                    "{flag} {invalid}"
                );
            }
            for other in &distances[..index] {
                assert!(Args::try_parse_from(["game", flag, "3", *other, "1"]).is_err());
            }
            for checkpoint in ["--resume-checkpoint", "--save-checkpoint"] {
                assert!(
                    Args::try_parse_from(["game", flag, "3", checkpoint, "state.json"]).is_err()
                );
            }
        }
    }
}

#[cfg(all(test, feature = "graphics"))]
mod session_tests;
#[cfg(test)]
mod wet_balance_tests;
