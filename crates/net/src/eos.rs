//! EOS race invitations and local runtime configuration. Credentials are never invitations.
use anyhow::{Context, Result, ensure};
use std::{fmt, path::PathBuf};
mod attempt;
mod paths;
pub use paths::{RuntimePaths, library_filename};
pub mod discovery;
pub mod discovery_ping;
pub mod lobby;
pub mod ping;
pub mod reconnect;
pub mod roster;
pub(crate) mod service;
pub use service::{
    ExternalEventLoop, MainThread, WindowContext, enter_external_event_loop,
    initialize_main_thread, needs_updates, set_window_context, tick_main_thread,
};

#[derive(Clone)]
pub struct Invitation {
    pub lobby: Option<String>,
    pub host: String,
    pub socket: String,
}
impl fmt::Debug for Invitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private EOS invitation]")
    }
}
impl Invitation {
    pub fn encode(&self) -> String {
        if let Some(lobby) = &self.lobby {
            return format!("rreos2://{}#{}#{}", self.host, self.socket, lobby);
        }
        format!("rreos1://{}#{}", self.host, self.socket)
    }
    pub fn socket() -> Result<String> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes)
            .map_err(|_| anyhow::anyhow!("Cannot generate EOS invitation"))?;
        Ok(crate::assets::hex(&bytes))
    }
}
impl std::str::FromStr for Invitation {
    type Err = anyhow::Error;
    fn from_str(value: &str) -> Result<Self> {
        if let Some(value) = value.trim().strip_prefix("rreos2://") {
            let fields: Vec<_> = value.split('#').collect();
            ensure!(
                fields.len() == 3
                    && !fields[2].is_empty()
                    && fields[2].len() <= 64
                    && fields[2]
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-'),
                "Invalid private lobby invitation"
            );
            let mut invite: Self = format!("rreos1://{}#{}", fields[0], fields[1]).parse()?;
            invite.lobby = Some(fields[2].into());
            return Ok(invite);
        }
        let (host, socket) = value
            .trim()
            .strip_prefix("rreos1://")
            .and_then(|v| v.split_once('#'))
            .context("Paste a complete rreos1:// invitation")?;
        ensure!(
            [host, socket]
                .iter()
                .all(|v| v.len() == 32 && v.bytes().all(|b| b.is_ascii_hexdigit())),
            "Invalid EOS invitation"
        );
        Ok(Self {
            lobby: None,
            host: host.to_ascii_lowercase(),
            socket: socket.to_ascii_lowercase(),
        })
    }
}

#[derive(Clone)]
pub struct Options {
    pub public_lobby: bool,
    pub discovery: Option<discovery::Selection>,
    pub diagnostics_root: PathBuf,
    pub library: PathBuf,
    /// Explicit/development file, or the compiled player configuration when absent.
    pub config: Option<PathBuf>,
    pub cache: PathBuf,
    /// Retain bounded, filtered SDK P2P text in this attempt's private directory.
    pub p2p_log: bool,
    /// None hosts on a fresh private socket; Some joins only this host/socket.
    pub invitation: Option<Invitation>,
    pub invite_out: Option<PathBuf>,
}
impl Options {
    pub(crate) fn read_config(&self) -> Result<crate::eos_sdk::Config> {
        match &self.config {
            Some(path) => crate::eos_sdk::Config::read(path),
            None => crate::eos_sdk::Config::embedded(),
        }
    }

    pub fn library_default() -> Result<PathBuf> {
        Ok(RuntimePaths::discover(std::path::Path::new("."))?.library)
    }
}

#[derive(Clone, Default)]
pub struct Status {
    pub host_ping: ping::Ping,
    pub lobby_control: roster::Control,
    pub member_id: Option<String>,
    pub invitation: Option<String>,
    pub diagnostics: crate::eos_sdk::Diagnostics,
    /// Set only after the application's terminal results handshake succeeds.
    pub race_completed: bool,
}

pub(crate) struct InvitationFile {
    path: PathBuf,
    contents: String,
}
impl InvitationFile {
    pub fn create(path: PathBuf, contents: String) -> Result<Self> {
        use std::io::Write;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&path)
            .context("EOS invitation output must be a new file in an existing directory")?;
        file.write_all(contents.as_bytes())?;
        Ok(Self { path, contents })
    }
}
impl Drop for InvitationFile {
    fn drop(&mut self) {
        if std::fs::read_to_string(&self.path).is_ok_and(|v| v == self.contents) {
            // Best-effort cleanup at shutdown; a stale invitation is harmless.
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_configuration_failure_never_uses_embedded_credentials() {
        let root = std::env::temp_dir().join(crate::profiles::new_id());
        std::fs::create_dir(&root).unwrap();
        let config = root.join("override.json");
        let mut options = Options {
            public_lobby: false,
            discovery: None,
            diagnostics_root: root.clone(),
            library: "unused".into(),
            config: Some(config.clone()),
            cache: root.clone(),
            p2p_log: false,
            invitation: None,
            invite_out: None,
        };
        assert!(options.read_config().is_err());
        std::fs::write(&config, b"invalid-sensitive-fixture").unwrap();
        let error = options.read_config().err().unwrap().to_string();
        assert!(!error.contains("sensitive-fixture"));
        let player = serde_json::json!({"product_id":"fixture", "sandbox_id":"fixture", "deployment_id":"fixture", "client_id":"fixture", "client_secret":"fixture-only"});
        std::fs::write(&config, serde_json::to_vec(&player).unwrap()).unwrap();
        assert!(options.read_config().is_ok());
        options.config = None;
        assert_eq!(
            options.read_config().is_ok(),
            crate::eos_sdk::Config::has_embedded()
        );
        if !crate::eos_sdk::Config::has_embedded() {
            let error = options.read_config().err().unwrap().to_string();
            assert!(error.contains("no embedded EOS configuration"));
            assert!(!error.contains("Invalid EOS config JSON"));
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn lobby_invitations_round_trip_without_exposing_capabilities_in_errors() {
        let invite = Invitation {
            host: "a".repeat(32),
            socket: "b".repeat(32),
            lobby: Some("01234567-89ab-cdef-0123-456789abcdef".into()),
        };
        assert_eq!(
            invite.encode().parse::<Invitation>().unwrap().encode(),
            invite.encode()
        );
        assert_eq!(format!("{invite:?}"), "[private EOS invitation]");
        for tail in ["", "abc#extra", "a/b", "a\nb"] {
            let invalid = format!("rreos2://{}#{}#{tail}", invite.host, invite.socket);
            let error = invalid.parse::<Invitation>().unwrap_err().to_string();
            assert!(!error.contains(&invite.host));
        }
        assert!(
            format!(
                "rreos2://{}#{}#{}",
                invite.host,
                invite.socket,
                "a".repeat(65)
            )
            .parse::<Invitation>()
            .is_err()
        );
    }
    #[test]
    fn invitations_are_bounded_redacted_and_unique() {
        let invite = Invitation {
            lobby: None,
            host: "1".repeat(32),
            socket: Invitation::socket().unwrap(),
        };
        let parsed: Invitation = invite.encode().parse().unwrap();
        assert_eq!(parsed.encode(), invite.encode());
        assert!(!format!("{parsed:?}").contains(&invite.socket));
        assert_ne!(invite.socket, Invitation::socket().unwrap());
        for invalid in [
            "rreos1://abc#def".into(),
            format!("{}extra", invite.encode()),
            format!("rreos1://{}#{}", "1".repeat(32), "!".repeat(32)),
            "127.0.0.1:12900".into(),
        ] {
            assert!(invalid.parse::<Invitation>().is_err());
        }
    }
}
