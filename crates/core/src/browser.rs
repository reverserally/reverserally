//! Open a trusted link in the desktop's default browser.
use std::process::{Command, Stdio};

pub fn open(url: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    let mut command = {
        let mut command = Command::new("rundll32.exe");
        command.arg("url.dll,FileProtocolHandler");
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut command = Command::new("xdg-open");

    // Some desktop openers wait for the browser to exit.
    let mut child = command.arg(url).stdin(Stdio::null()).spawn()?;
    std::thread::spawn(move || {
        if !child.wait().is_ok_and(|status| status.success()) {
            eprintln!("Could not open the browser.");
        }
    });
    Ok(())
}
