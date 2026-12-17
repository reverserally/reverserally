//! One-click updates for desktop packages.
//!
//! A build made with `cargo xtask dist --update-feed URL` checks that feed when
//! the menu opens and offers a newer signed release. A worker downloads it into
//! `.update/` inside the installation and checks every file; the swap runs after
//! the window closes, then the game starts again. Development builds have no
//! feed URL and never check. See docs/SETUP.md#make-a-portable-directory.
pub mod feed;
pub mod stage;
pub mod swap;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io::Read, path::Path, sync::Mutex, time::Duration};

/// Update work inside the installation; packages never list it.
pub const DIRECTORY: &str = ".update";
pub const STAGING: &str = "staging";
pub const DOWNLOAD: &str = "download";
/// The files the last update replaced, kept until the next one.
pub const PREVIOUS: &str = "previous";

/// The release builder's name for this platform, when it publishes one.
pub const PLATFORM: Option<&str> = if cfg!(all(windows, target_arch = "x86_64")) {
    Some("windows-x64")
} else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
    Some("linux-x64")
} else {
    None
};

/// Every build trusts these keys for good; the release builder signs with one.
const TRUSTED: &str = include_str!("../../../resources/update-feed.pub");

/// Development builds and platforms without release packages never check.
pub fn configured() -> bool {
    crate::release::UPDATE_FEED.is_some() && PLATFORM.is_some()
}

pub fn check_for_updates() -> Result<Option<feed::Release>> {
    let (Some(folders), Some(platform)) = (crate::release::UPDATE_FEED, PLATFORM) else {
        return Ok(None);
    };
    check_feeds(folders, &trusted_keys()?, platform, crate::release::VERSION)
}

/// The first verified offer wins. The public feed may be absent until launch.
fn check_feeds(
    folders: &str,
    trusted: &[[u8; 32]],
    platform: &str,
    running: &str,
) -> Result<Option<feed::Release>> {
    let mut folders = folders.split(' ').peekable();
    while let Some(folder) = folders.next() {
        let url = format!("{folder}{platform}.json");
        match check(&url, trusted, platform, running) {
            Ok(None) => continue,
            Err(error) if folders.peek().is_some() => {
                eprintln!("Update check failed, trying fallback: {error:#}");
            }
            result => return result,
        }
    }
    Ok(None)
}

pub fn trusted_keys() -> Result<Vec<[u8; 32]>> {
    feed::trusted_keys(TRUSTED)
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Entry {
    pub bytes: u64,
    pub sha256: String,
}

/// `package.json`: every shipped file with its size and SHA-256. Later
/// packages may add fields; a different `schema` cannot be updated in place.
#[derive(Clone, Debug, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    pub executable: String,
    pub files: BTreeMap<String, Entry>,
}

impl Manifest {
    pub const MAX_BYTES: usize = 16 << 20;

    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let manifest: Self = serde_json::from_slice(bytes).context("Read package.json")?;
        ensure!(
            manifest.schema == 3,
            "package.json schema {} cannot be updated in place",
            manifest.schema
        );
        ensure!(
            manifest.files.len() <= 100_000,
            "package.json lists too many files"
        );
        for (path, entry) in &manifest.files {
            ensure!(valid_path(path), "Invalid package path {path:?}");
            ensure!(
                entry.sha256.len() == 64
                    && entry
                        .sha256
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
                "Invalid checksum for {path}"
            );
        }
        ensure!(
            !manifest.executable.contains('/') && manifest.files.contains_key(&manifest.executable),
            "package.json names no executable"
        );
        Ok(manifest)
    }

    pub fn read(path: &Path) -> Result<Self> {
        Self::parse(&crate::assets::records::read_bounded(
            path,
            Self::MAX_BYTES,
        )?)
        .with_context(|| format!("Read {}", path.display()))
    }
}

/// A relative package path that stays inside the installation.
pub fn valid_path(path: &str) -> bool {
    path.len() <= 1024
        && path != "package.json"
        && !path.contains(['\\', ':', '\0'])
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
        && !path
            .split('/')
            .next()
            .is_some_and(|first| first.eq_ignore_ascii_case(DIRECTORY))
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path).with_context(|| format!("Read {}", path.display()))?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 256 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            return Ok(format!("{:x}", hash.finalize()));
        }
        hash.update(&buffer[..count]);
    }
}

/// Plain HTTP is accepted only from test servers on this machine.
fn loopback(url: &str) -> bool {
    url.parse::<ureq::http::Uri>()
        .is_ok_and(|uri| matches!(uri.host(), Some("127.0.0.1" | "localhost" | "[::1]")))
}

/// No cookies, no query and a generic agent name: the request identifies no one.
pub fn agent(url: &str, timeout: Option<Duration>) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(!loopback(url))
        .user_agent("ReverseRally")
        .max_redirects(10)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_global(timeout)
        .build()
        .into()
}

/// Fetch and verify the feed; a release only when it is newer than `running`.
fn check(
    url: &str,
    trusted: &[[u8; 32]],
    platform: &str,
    running: &str,
) -> Result<Option<feed::Release>> {
    let mut response = agent(url, Some(Duration::from_secs(30)))
        .get(url)
        .call()
        .with_context(|| format!("Check {url}"))?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(feed::MAX_BYTES as u64)
        .read_to_vec()?;
    let release = feed::verify(&bytes, trusted)?;
    ensure!(
        release.url.starts_with("https://") || loopback(&release.url),
        "The update download must use https"
    );
    Ok(feed::offered(&release, platform, running)?.then_some(release))
}

/// Hold this while staging or swapping; another game instance waits its turn.
pub fn lock(root: &Path) -> Result<std::fs::File> {
    let directory = root.join(DIRECTORY);
    std::fs::create_dir_all(&directory)?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(directory.join("lock"))?;
    file.try_lock()
        .context("Another ReverseRally window is updating this installation")?;
    Ok(file)
}

/// Remove downloads and staged files; the previous version's files stay.
pub fn remove_work(root: &Path) -> Result<()> {
    for name in [STAGING, DOWNLOAD] {
        match std::fs::remove_dir_all(root.join(DIRECTORY).join(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(e).with_context(|| format!("Remove {DIRECTORY}/{name}"));
            }
            _ => (),
        }
    }
    Ok(())
}

static PENDING: Mutex<Option<feed::Release>> = Mutex::new(None);
static NOTICE: Mutex<Option<String>> = Mutex::new(None);

/// The menu staged this release; install it once the window has closed.
pub fn request_install(release: feed::Release) {
    *PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(release);
}

/// A message for the menu about an update finished or undone at startup.
pub fn take_notice() -> Option<String> {
    NOTICE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
}

/// Start this installation's game again with the same arguments.
fn restart(root: &Path) -> Result<()> {
    let executable = Manifest::read(&root.join("package.json"))
        .map(|manifest| root.join(manifest.executable))
        .or_else(|_| std::env::current_exe())?;
    std::process::Command::new(&executable)
        .args(std::env::args_os().skip(1))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .with_context(|| format!("Start {}", executable.display()))?;
    Ok(())
}

/// Finish or undo an earlier update before anything else starts. True when
/// this process must exit because the installed game was started instead.
pub fn recover_at_startup(running: &str) -> Result<bool> {
    let root = crate::paths::executable_directory()?;
    if !root.join(DIRECTORY).join("swap.json").try_exists()? {
        return Ok(false);
    }
    let _lock = lock(&root)?;
    let notice = match swap::recover(&root, running)? {
        swap::Recovery::None => return Ok(false),
        swap::Recovery::Restart => {
            restart(&root)?;
            return Ok(true);
        }
        swap::Recovery::Updated { to } => format!("Updated to {to}"),
        swap::Recovery::RolledBack { to, error } => {
            format!("The update to {to} failed and was undone: {error}")
        }
    };
    eprintln!("{notice}");
    *NOTICE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(notice);
    Ok(false)
}

/// After the window closed: swap in a staged release, then start the game
/// again, updated or rolled back.
pub fn install_pending(running: &str) -> Result<()> {
    let Some(release) = PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
    else {
        return Ok(());
    };
    let root = crate::paths::executable_directory()?;
    let installed = {
        let _lock = lock(&root)?;
        swap::install(&root, running, &release.build())
    };
    // The journal keeps a failure for the restarted game to report.
    if let Err(error) = installed {
        eprintln!("{error:#}");
    }
    restart(&root)
}
