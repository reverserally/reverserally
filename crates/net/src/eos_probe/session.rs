//! Reuse the authenticated platform between searches and lobby sessions.
//! Socket ownership changes; the EOS login and underlying P2P transport do not.
use super::*;
use std::{
    cell::RefCell,
    ops::{Deref, DerefMut},
    path::PathBuf,
};

#[derive(PartialEq, Eq)]
struct Key {
    library: PathBuf,
    config: Config,
    cache: PathBuf,
    force_relay: bool,
}
struct Idle {
    key: Key,
    client: Client,
}
thread_local! {
    static IDLE: RefCell<Option<Idle>> = const { RefCell::new(None) };
}

/// A role must confirm that its asynchronous callbacks have completed before
/// returning this platform. Otherwise release it while callback storage is live.
pub struct SessionClient {
    client: Option<Client>,
    key: Option<Key>,
    pub(super) reusable: bool,
}
impl Deref for SessionClient {
    type Target = Client;
    fn deref(&self) -> &Client {
        self.client.as_ref().unwrap()
    }
}
impl DerefMut for SessionClient {
    fn deref_mut(&mut self) -> &mut Client {
        self.client.as_mut().unwrap()
    }
}
impl SessionClient {
    pub fn open_socket(
        library: &Path,
        config: Config,
        cache: &Path,
        force_relay: bool,
        name: &str,
        listen: bool,
    ) -> Result<Self> {
        ensure!(
            library.is_absolute() && library.is_file(),
            "--sdk-library must be an absolute path to the Epic SDK binary"
        );
        ensure!(
            !name.is_empty() && name.len() <= 32 && name.bytes().all(|b| b.is_ascii_alphanumeric()),
            "Invalid EOS socket name"
        );
        std::fs::create_dir_all(cache).context("Create EOS cache directory")?;
        let key = Key {
            library: std::fs::canonicalize(library)?,
            config,
            cache: std::fs::canonicalize(cache)?,
            force_relay,
        };
        let idle = IDLE.with(|slot| slot.borrow_mut().take());
        let mut client = if let Some(idle) = idle.filter(|idle| idle.key == key) {
            let mut client = idle.client;
            let mut socket = socket_id();
            socket.SocketName.fill(0);
            for (out, byte) in socket.SocketName.iter_mut().zip(name.bytes()) {
                *out = byte as c_char;
            }
            client.socket = socket;
            reset_route(&mut client.state, socket, listen);
            if !client.local.is_null() {
                client.subscribe_socket()?;
            }
            client.state.timeline.record("platform_reused", json!({}));
            client
        } else {
            Client::open_socket(
                library,
                key.config.clone(),
                cache,
                force_relay,
                name,
                listen,
            )?
        };
        client.state.diagnostics.sdk_version = client.version();
        Ok(Self {
            client: Some(client),
            key: Some(key),
            reusable: false,
        })
    }
}
impl Drop for SessionClient {
    fn drop(&mut self) {
        let Some(mut client) = self.client.take() else {
            return;
        };
        if !self.reusable || client.local.is_null() {
            return;
        }
        client.unsubscribe_socket();
        client.close_socket();
        client.peer = ptr::null_mut();
        reset_route(&mut client.state, client.socket, false);
        client.p2p_log.take();
        IDLE.with(|slot| {
            *slot.borrow_mut() = Some(Idle {
                client,
                key: self.key.take().unwrap(),
            })
        });
    }
}

fn reset_route(state: &mut Callbacks, socket: EOS_P2P_SocketId, listen: bool) {
    // Keep the stable callback allocation and all authentication state, including
    // an in-flight token refresh. Only the previous role's transport state ends.
    state.multiple = None;
    state.lobby_requests = Default::default();
    state.expected_peer = ptr::null_mut();
    state.accept_pending = false;
    state.network = None;
    state.socket = Some(socket);
    state.allow_incoming = listen;
    state.diagnostics = Diagnostics {
        phase: "awaiting_peer",
        ..Default::default()
    };
    state.timeline = Default::default();
}

pub(crate) fn tick_idle() {
    IDLE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some(idle) = slot.as_mut()
            && let Err(error) = idle.client.tick()
        {
            eprintln!("EOS idle session ended: {error:#}");
            slot.take();
        }
    });
}
pub(super) fn shutdown() {
    IDLE.with(|slot| {
        slot.borrow_mut().take();
    });
}

impl Client {
    fn unsubscribe_socket(&mut self) {
        unsafe {
            for (id, remove) in [
                (
                    &mut self.request_notification,
                    self.api.EOS_P2P_RemoveNotifyPeerConnectionRequest,
                ),
                (
                    &mut self.interrupted_notification,
                    self.api.EOS_P2P_RemoveNotifyPeerConnectionInterrupted,
                ),
                (
                    &mut self.closed_notification,
                    self.api.EOS_P2P_RemoveNotifyPeerConnectionClosed,
                ),
                (
                    &mut self.notification,
                    self.api.EOS_P2P_RemoveNotifyPeerConnectionEstablished,
                ),
            ] {
                if *id != 0 {
                    remove(self.p2p, *id);
                    *id = 0;
                }
            }
        }
    }
    fn close_socket(&self) {
        if !self.local.is_null() {
            unsafe {
                (self.api.EOS_P2P_CloseConnections)(
                    self.p2p,
                    &EOS_P2P_CloseConnectionsOptions {
                        ApiVersion: EOS_P2P_CLOSECONNECTIONS_API_LATEST as i32,
                        LocalUserId: self.local,
                        SocketId: &self.socket,
                    },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires explicit RR_EOS_TEST_LIBRARY and RR_EOS_TEST_CONFIG, and EOS network access"]
    fn live_search_refresh_and_lobby_keep_the_same_authenticated_platform() -> Result<()> {
        use std::time::{Duration, Instant};
        struct Shutdown;
        impl Drop for Shutdown {
            fn drop(&mut self) {
                shutdown_runtime();
            }
        }
        let _shutdown = Shutdown;
        let options = crate::eos::Options {
            library: std::env::var_os("RR_EOS_TEST_LIBRARY")
                .context("RR_EOS_TEST_LIBRARY")?
                .into(),
            config: Some(
                std::env::var_os("RR_EOS_TEST_CONFIG")
                    .context("RR_EOS_TEST_CONFIG")?
                    .into(),
            ),
            cache: std::env::temp_dir()
                .join(format!("rr-eos-session-{}", crate::profiles::new_id())),
            diagnostics_root: std::env::temp_dir(),
            public_lobby: false,
            discovery: None,
            p2p_log: false,
            invitation: None,
            invite_out: None,
        };
        let mut identity = None;
        // Refresh twice, host/leave, then repeat without releasing or relogging.
        for round in 0..4 {
            let mut search = discovery::Search::open(&options)?;
            let deadline = Instant::now() + Duration::from_secs(60);
            while search.tick()?.is_none() {
                ensure!(Instant::now() < deadline, "Search timed out");
                wait_for_events();
            }
            drop(search);
            let current = IDLE.with(|slot| {
                let slot = slot.borrow();
                let idle = slot
                    .as_ref()
                    .expect("completed search must retain its platform");
                (idle.client.platform, idle.client.local)
            });
            assert!(!current.1.is_null());
            if let Some(previous) = identity {
                assert_eq!(current, previous);
            }
            identity = Some(current);
            if round % 2 == 1 {
                let mut lobby =
                    lobby::Lobby::open(&options, &crate::eos::Invitation::socket()?, 4)?;
                assert_eq!((lobby.client.platform, lobby.client.local), current);
                let deadline = Instant::now() + Duration::from_secs(60);
                while lobby.id().is_none() {
                    lobby.tick()?;
                    ensure!(Instant::now() < deadline, "Create lobby timed out");
                    wait_for_events();
                }
                lobby.begin_close();
                let deadline = Instant::now() + Duration::from_secs(15);
                while !lobby.closed() {
                    lobby.tick()?;
                    ensure!(Instant::now() < deadline, "Destroy lobby timed out");
                    wait_for_events();
                }
                drop(lobby);
                assert!(IDLE.with(|slot| slot.borrow().is_some()));
            }
            tick_idle();
        }
        Ok(())
    }
    #[test]
    fn role_handoff_keeps_login_callbacks_but_discards_previous_peer_state() {
        let local = ptr::without_provenance_mut(1);
        let remote = ptr::without_provenance_mut(2);
        let mut state = Callbacks {
            local_user: local,
            login: Some((EOS_EResult_EOS_Success, local, ptr::null_mut())),
            refresh_login: true,
            expected_peer: remote,
            accept_pending: true,
            network: Some(EOS_ENetworkConnectionType_EOS_NCT_DirectConnection),
            multiple: Some([(2, lobby::Peer::default())].into()),
            diagnostics: Diagnostics {
                close_reason: Some("TimedOut"),
                ..Default::default()
            },
            ..Default::default()
        };
        state.lobby_requests.remember(2, std::time::Instant::now());
        reset_route(&mut state, socket_id(), false);
        assert_eq!(state.local_user, local);
        assert_eq!(state.login.unwrap().1, local);
        assert!(state.refresh_login);
        assert!(state.expected_peer.is_null());
        assert!(!state.accept_pending);
        assert!(state.multiple.is_none());
        assert!(state.network.is_none());
        assert!(state.diagnostics.close_reason.is_none());
        assert!(!unsafe { state.selected(local, remote, &socket_id()) });
    }
}
