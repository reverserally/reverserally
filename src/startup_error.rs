//! Fatal errors must remain readable when the game is launched without a terminal.
use anyhow::Error;
use std::{fmt::Write, path::Path};

fn description(error: &Error, directory: Option<&Path>) -> String {
    let mut message = format!("ReverseRally: {error:#}");
    if let Some(directory) = directory {
        match reverserally_engine::logging::append_startup_error(
            directory,
            crate::BUILD_VERSION,
            &message,
        ) {
            Ok(path) => write!(message, "\n\nDiagnostic log: {}", path.display()).unwrap(),
            Err(error) => {
                write!(message, "\n\nCould not save the diagnostic log: {error:#}").unwrap()
            }
        }
    }
    message
}

pub(crate) fn report(error: &Error, directory: Option<&Path>, show_dialog: bool) {
    let message = description(error, directory);
    eprintln!("{message}");
    if show_dialog {
        show(&message);
    }
}

fn show(_message: &str) {
    #[cfg(feature = "graphics")]
    rfd::MessageDialog::new()
        .set_title("ReverseRally error")
        .set_level(rfd::MessageLevel::Error)
        .set_description(_message)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_report_keeps_the_fault_and_previous_log_without_rewriting_settings() {
        let directory = std::env::temp_dir().join(reverserally_engine::profiles::new_id());
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("settings.json");
        let original = b"{invalid JSON}";
        std::fs::write(&path, original).unwrap();
        std::fs::write(directory.join("rr.log"), "previous run\n").unwrap();
        let error = reverserally_engine::settings::read(&path).unwrap_err();
        let message = description(&error, Some(&directory));
        assert!(message.contains(&path.display().to_string()));
        assert!(
            message.contains("key must be a string at line 1 column 2"),
            "{message}"
        );
        assert!(message.contains("Diagnostic log:"));
        let log = std::fs::read_to_string(directory.join("rr.log")).unwrap();
        assert!(log.starts_with("previous run\n"));
        assert!(log.contains("key must be a string at line 1 column 2"));
        assert_eq!(std::fs::read(&path).unwrap(), original);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn failed_log_write_does_not_hide_the_original_error() {
        let directory = std::env::temp_dir().join(reverserally_engine::profiles::new_id());
        std::fs::create_dir_all(directory.join("rr.log")).unwrap();
        let message = description(
            &anyhow::anyhow!("settings.json: missing field log_to_file"),
            Some(&directory),
        );
        assert!(message.contains("settings.json: missing field log_to_file"));
        assert!(message.contains("Could not save the diagnostic log:"));
        std::fs::remove_dir_all(directory).unwrap();
    }
}
