//! The game's log file also captures Bevy's messages. The capture itself, and
//! its own markers, are tested in `reverserally_engine::logging`.
use reverserally_engine::logging::LogCapture;

// Run capture in its own process so concurrent tests keep their console handles.
#[test]
fn capture_child() {
    let Some(directory) = std::env::var_os("REVERSERALLY_LOG_TEST_DIRECTORY") else {
        return;
    };
    let capture = LogCapture::start(std::path::Path::new(&directory), "test-build").unwrap();
    let mut app = bevy::app::App::new();
    app.add_plugins(bevy::log::LogPlugin::default());
    bevy::log::warn!("engine capture marker");
    drop(capture);
}

#[test]
fn capture_includes_engine_messages() {
    let directory = std::env::temp_dir().join(reverserally_engine::profiles::new_id());
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "log_capture_tests::capture_child", "--nocapture"])
        .env("REVERSERALLY_LOG_TEST_DIRECTORY", &directory)
        .env_remove("RUST_LOG")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let text = std::fs::read_to_string(directory.join("rr.log")).unwrap();
    assert!(text.contains("engine capture marker"), "{text}");
    std::fs::remove_dir_all(directory).unwrap();
}
