//! Shared single-threaded dynamic SDK boundary for the probe and race main thread.
//! All callbacks run during Tick. Their boxed context outlives platform release.
use anyhow::{Context, Result, ensure};
use eos_sys::*;
use libloading::Library;
use serde::Serialize;
use serde_json::json;
#[path = "discovery.rs"]
pub mod discovery;
#[path = "discovery_ping.rs"]
mod discovery_ping;
#[path = "lobby.rs"]
pub mod lobby;
#[path = "p2p_log.rs"]
mod p2p_log;
#[path = "runtime.rs"]
mod runtime;
#[path = "session.rs"]
mod session;
pub use session::SessionClient;
pub(crate) use session::tick_idle;
#[path = "timing.rs"]
mod timing;
use std::{
    ffi::{CStr, CString, c_char, c_void},
    marker::PhantomData,
    path::Path,
    ptr,
    rc::Rc,
    sync::{Arc, Mutex, MutexGuard},
};
pub use timing::Timing;

/// Wait between SDK ticks while allowing native platform work to complete.
pub fn wait_for_events() {
    events(true);
}
/// Poll native work for CLI/headless callers outside a graphical event loop.
pub fn pump_events() {
    events(false);
}
fn events(wait: bool) {
    #[cfg(target_os = "macos")]
    {
        #[link(name = "CoreFoundation", kind = "framework")]
        unsafe extern "C" {
            static kCFRunLoopDefaultMode: *const c_void;
            fn CFRunLoopRunInMode(
                mode: *const c_void,
                seconds: f64,
                return_after_source_handled: u8,
            ) -> i32;
        }
        // EOS device identity and HTTP work need the native run loop even in
        // this headless probe. Keep it on the SDK's calling thread and bound
        // the wait to the same five milliseconds used on other platforms.
        // SAFETY: CoreFoundation supplies the process-lifetime default mode;
        // this call runs the current thread's run loop with no borrowed data.
        unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, if wait { 0.005 } else { 0. }, 0) };
    }
    #[cfg(not(target_os = "macos"))]
    if wait {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

// Platforms remain single-client, but SDK initialization spans every session.
static INSTANCE: Mutex<()> = Mutex::new(());
static RUNTIME: Mutex<runtime::Runtime<Api>> = Mutex::new(runtime::Runtime::new());

/// Call after all platforms are dropped, only at application shutdown.
pub(crate) fn shutdown_runtime() {
    session::shutdown();
    let result = RUNTIME.lock().unwrap().shutdown(|api| {
        let result = unsafe { (api.EOS_Shutdown)() };
        ensure!(
            result == EOS_EResult_EOS_Success,
            "EOS_Shutdown failed ({result})"
        );
        Ok(())
    });
    if let Err(error) = result {
        eprintln!("EOS shutdown: {error:#}");
    }
}

macro_rules! api {
    ($($name:ident: $ty:ty),+ $(,)?) => {
        #[expect(non_snake_case, reason = "fields keep the EOS C function names")]
        struct Api {
            $($name: $ty,)+
            // eos-sys 0.1.1 omits eos_version.h; this API has no arguments.
            EOS_GetVersion: unsafe extern "C" fn() -> *const c_char,
            _library: Library,
        }
        impl Api {
            unsafe fn load(path: &Path) -> Result<Self> {
                // The user explicitly selects the trusted native SDK binary.
                let library = unsafe { Library::new(path) }.context("Load EOS SDK library")?;
                $(const _: $ty = eos_sys::$name;)+ // Check every signature against the bindings.
                Ok(Self {
                    $($name: unsafe { *library.get::<$ty>(concat!(stringify!($name), "\0").as_bytes())
                        .with_context(|| concat!("Missing SDK symbol ", stringify!($name)))? },)+
                    EOS_GetVersion: unsafe { *library.get(b"EOS_GetVersion\0").context("Missing SDK version symbol")? },
                    _library: library,
                })
            }
        }
    };
}
api! {
    EOS_Lobby_CreateLobbySearch: unsafe extern "C" fn(EOS_HLobby, *const EOS_Lobby_CreateLobbySearchOptions, *mut EOS_HLobbySearch) -> EOS_EResult,
    EOS_LobbySearch_SetParameter: unsafe extern "C" fn(EOS_HLobbySearch, *const EOS_LobbySearch_SetParameterOptions) -> EOS_EResult,
    EOS_LobbySearch_Find: unsafe extern "C" fn(EOS_HLobbySearch, *const EOS_LobbySearch_FindOptions, *mut c_void, EOS_LobbySearch_OnFindCallback),
    EOS_LobbySearch_GetSearchResultCount: unsafe extern "C" fn(EOS_HLobbySearch, *const EOS_LobbySearch_GetSearchResultCountOptions) -> u32,
    EOS_LobbySearch_CopySearchResultByIndex: unsafe extern "C" fn(EOS_HLobbySearch, *const EOS_LobbySearch_CopySearchResultByIndexOptions, *mut EOS_HLobbyDetails) -> EOS_EResult,
    EOS_LobbySearch_Release: unsafe extern "C" fn(EOS_HLobbySearch),
    EOS_LobbyDetails_CopyInfo: unsafe extern "C" fn(EOS_HLobbyDetails, *const EOS_LobbyDetails_CopyInfoOptions, *mut *mut EOS_LobbyDetails_Info) -> EOS_EResult,
    EOS_LobbyDetails_Info_Release: unsafe extern "C" fn(*mut EOS_LobbyDetails_Info),
    EOS_Lobby_UpdateLobbyModification: unsafe extern "C" fn(EOS_HLobby, *const EOS_Lobby_UpdateLobbyModificationOptions, *mut EOS_HLobbyModification) -> EOS_EResult,
    EOS_Lobby_UpdateLobby: unsafe extern "C" fn(EOS_HLobby, *const EOS_Lobby_UpdateLobbyOptions, *mut c_void, EOS_Lobby_OnUpdateLobbyCallback),
    EOS_LobbyModification_AddAttribute: unsafe extern "C" fn(EOS_HLobbyModification, *const EOS_LobbyModification_AddAttributeOptions) -> EOS_EResult,
    EOS_LobbyModification_AddMemberAttribute: unsafe extern "C" fn(EOS_HLobbyModification, *const EOS_LobbyModification_AddMemberAttributeOptions) -> EOS_EResult,
    EOS_LobbyModification_Release: unsafe extern "C" fn(EOS_HLobbyModification),
    EOS_LobbyModification_SetPermissionLevel: unsafe extern "C" fn(EOS_HLobbyModification, *const EOS_LobbyModification_SetPermissionLevelOptions) -> EOS_EResult,
    EOS_LobbyModification_SetBucketId: unsafe extern "C" fn(EOS_HLobbyModification, *const EOS_LobbyModification_SetBucketIdOptions) -> EOS_EResult,
    EOS_LobbyDetails_CopyAttributeByKey: unsafe extern "C" fn(EOS_HLobbyDetails, *const EOS_LobbyDetails_CopyAttributeByKeyOptions, *mut *mut EOS_Lobby_Attribute) -> EOS_EResult,
    EOS_LobbyDetails_CopyMemberAttributeByKey: unsafe extern "C" fn(EOS_HLobbyDetails, *const EOS_LobbyDetails_CopyMemberAttributeByKeyOptions, *mut *mut EOS_Lobby_Attribute) -> EOS_EResult,
    EOS_Lobby_Attribute_Release: unsafe extern "C" fn(*mut EOS_Lobby_Attribute),
    EOS_Lobby_AddNotifyLobbyUpdateReceived: unsafe extern "C" fn(EOS_HLobby, *const EOS_Lobby_AddNotifyLobbyUpdateReceivedOptions, *mut c_void, EOS_Lobby_OnLobbyUpdateReceivedCallback) -> EOS_NotificationId,
    EOS_Lobby_RemoveNotifyLobbyUpdateReceived: unsafe extern "C" fn(EOS_HLobby, EOS_NotificationId),
    EOS_Lobby_AddNotifyLobbyMemberUpdateReceived: unsafe extern "C" fn(EOS_HLobby, *const EOS_Lobby_AddNotifyLobbyMemberUpdateReceivedOptions, *mut c_void, EOS_Lobby_OnLobbyMemberUpdateReceivedCallback) -> EOS_NotificationId,
    EOS_Lobby_RemoveNotifyLobbyMemberUpdateReceived: unsafe extern "C" fn(EOS_HLobby, EOS_NotificationId),
    EOS_Platform_GetAuthInterface: unsafe extern "C" fn(EOS_HPlatform) -> EOS_HAuth,
    EOS_Auth_Login: unsafe extern "C" fn(EOS_HAuth, *const EOS_Auth_LoginOptions, *mut c_void, EOS_Auth_OnLoginCallback),
    EOS_Auth_CopyIdToken: unsafe extern "C" fn(EOS_HAuth, *const EOS_Auth_CopyIdTokenOptions, *mut *mut EOS_Auth_IdToken) -> EOS_EResult,
    EOS_Auth_IdToken_Release: unsafe extern "C" fn(*mut EOS_Auth_IdToken),
    EOS_Platform_GetLobbyInterface: unsafe extern "C" fn(EOS_HPlatform) -> EOS_HLobby,
    EOS_Lobby_CreateLobby: unsafe extern "C" fn(EOS_HLobby, *const EOS_Lobby_CreateLobbyOptions, *mut c_void, EOS_Lobby_OnCreateLobbyCallback),
    EOS_Lobby_JoinLobbyById: unsafe extern "C" fn(EOS_HLobby, *const EOS_Lobby_JoinLobbyByIdOptions, *mut c_void, EOS_Lobby_OnJoinLobbyByIdCallback),
    EOS_Lobby_DestroyLobby: unsafe extern "C" fn(EOS_HLobby, *const EOS_Lobby_DestroyLobbyOptions, *mut c_void, EOS_Lobby_OnDestroyLobbyCallback),
    EOS_Lobby_LeaveLobby: unsafe extern "C" fn(EOS_HLobby, *const EOS_Lobby_LeaveLobbyOptions, *mut c_void, EOS_Lobby_OnLeaveLobbyCallback),
    EOS_Lobby_CopyLobbyDetailsHandle: unsafe extern "C" fn(EOS_HLobby, *const EOS_Lobby_CopyLobbyDetailsHandleOptions, *mut EOS_HLobbyDetails) -> EOS_EResult,
    EOS_LobbyDetails_Release: unsafe extern "C" fn(EOS_HLobbyDetails),
    EOS_LobbyDetails_GetLobbyOwner: unsafe extern "C" fn(EOS_HLobbyDetails, *const EOS_LobbyDetails_GetLobbyOwnerOptions) -> EOS_ProductUserId,
    EOS_LobbyDetails_GetMemberCount: unsafe extern "C" fn(EOS_HLobbyDetails, *const EOS_LobbyDetails_GetMemberCountOptions) -> u32,
    EOS_LobbyDetails_GetMemberByIndex: unsafe extern "C" fn(EOS_HLobbyDetails, *const EOS_LobbyDetails_GetMemberByIndexOptions) -> EOS_ProductUserId,
    EOS_Lobby_AddNotifyLobbyMemberStatusReceived: unsafe extern "C" fn(EOS_HLobby, *const EOS_Lobby_AddNotifyLobbyMemberStatusReceivedOptions, *mut c_void, EOS_Lobby_OnLobbyMemberStatusReceivedCallback) -> EOS_NotificationId,
    EOS_Lobby_RemoveNotifyLobbyMemberStatusReceived: unsafe extern "C" fn(EOS_HLobby, EOS_NotificationId),
    EOS_P2P_CloseConnection: unsafe extern "C" fn(EOS_HP2P, *const EOS_P2P_CloseConnectionOptions) -> EOS_EResult,
    EOS_Initialize: unsafe extern "C" fn(*const EOS_InitializeOptions) -> EOS_EResult,
    EOS_Shutdown: unsafe extern "C" fn() -> EOS_EResult,
    EOS_EResult_ToString: unsafe extern "C" fn(EOS_EResult) -> *const c_char,
    EOS_Platform_Create: unsafe extern "C" fn(*const EOS_Platform_Options) -> EOS_HPlatform,
    EOS_Platform_Release: unsafe extern "C" fn(EOS_HPlatform),
    EOS_Platform_Tick: unsafe extern "C" fn(EOS_HPlatform),
    EOS_Platform_GetConnectInterface: unsafe extern "C" fn(EOS_HPlatform) -> EOS_HConnect,
    EOS_Platform_GetP2PInterface: unsafe extern "C" fn(EOS_HPlatform) -> EOS_HP2P,
    EOS_Connect_CreateDeviceId: unsafe extern "C" fn(EOS_HConnect, *const EOS_Connect_CreateDeviceIdOptions, *mut c_void, EOS_Connect_OnCreateDeviceIdCallback),
    EOS_Connect_Login: unsafe extern "C" fn(EOS_HConnect, *const EOS_Connect_LoginOptions, *mut c_void, EOS_Connect_OnLoginCallback),
    EOS_Connect_CreateUser: unsafe extern "C" fn(EOS_HConnect, *const EOS_Connect_CreateUserOptions, *mut c_void, EOS_Connect_OnCreateUserCallback),
    EOS_Connect_AddNotifyAuthExpiration: unsafe extern "C" fn(EOS_HConnect, *const EOS_Connect_AddNotifyAuthExpirationOptions, *mut c_void, EOS_Connect_OnAuthExpirationCallback) -> EOS_NotificationId,
    EOS_Connect_RemoveNotifyAuthExpiration: unsafe extern "C" fn(EOS_HConnect, EOS_NotificationId),
    EOS_ProductUserId_FromString: unsafe extern "C" fn(*const c_char) -> EOS_ProductUserId,
    EOS_ProductUserId_IsValid: unsafe extern "C" fn(EOS_ProductUserId) -> EOS_Bool,
    EOS_ProductUserId_ToString: unsafe extern "C" fn(EOS_ProductUserId, *mut c_char, *mut i32) -> EOS_EResult,
    EOS_P2P_SetRelayControl: unsafe extern "C" fn(EOS_HP2P, *const EOS_P2P_SetRelayControlOptions) -> EOS_EResult,
    EOS_P2P_SetPortRange: unsafe extern "C" fn(EOS_HP2P, *const EOS_P2P_SetPortRangeOptions) -> EOS_EResult,
    EOS_P2P_SetPacketQueueSize: unsafe extern "C" fn(EOS_HP2P, *const EOS_P2P_SetPacketQueueSizeOptions) -> EOS_EResult,
    EOS_P2P_GetPacketQueueInfo: unsafe extern "C" fn(EOS_HP2P, *const EOS_P2P_GetPacketQueueInfoOptions, *mut EOS_P2P_PacketQueueInfo) -> EOS_EResult,
    EOS_P2P_AddNotifyIncomingPacketQueueFull: unsafe extern "C" fn(EOS_HP2P, *const EOS_P2P_AddNotifyIncomingPacketQueueFullOptions, *mut c_void, EOS_P2P_OnIncomingPacketQueueFullCallback) -> EOS_NotificationId,
    EOS_P2P_RemoveNotifyIncomingPacketQueueFull: unsafe extern "C" fn(EOS_HP2P, EOS_NotificationId),
    EOS_P2P_SendPacket: unsafe extern "C" fn(EOS_HP2P, *const EOS_P2P_SendPacketOptions) -> EOS_EResult,
    EOS_P2P_ReceivePacket: unsafe extern "C" fn(EOS_HP2P, *const EOS_P2P_ReceivePacketOptions, *mut EOS_ProductUserId, *mut EOS_P2P_SocketId, *mut u8, *mut c_void, *mut u32) -> EOS_EResult,
    EOS_P2P_AddNotifyPeerConnectionEstablished: unsafe extern "C" fn(EOS_HP2P, *const EOS_P2P_AddNotifyPeerConnectionEstablishedOptions, *mut c_void, EOS_P2P_OnPeerConnectionEstablishedCallback) -> EOS_NotificationId,
    EOS_P2P_RemoveNotifyPeerConnectionEstablished: unsafe extern "C" fn(EOS_HP2P, EOS_NotificationId),
    EOS_P2P_AddNotifyPeerConnectionRequest: unsafe extern "C" fn(EOS_HP2P, *const EOS_P2P_AddNotifyPeerConnectionRequestOptions, *mut c_void, EOS_P2P_OnIncomingConnectionRequestCallback) -> EOS_NotificationId,
    EOS_P2P_RemoveNotifyPeerConnectionRequest: unsafe extern "C" fn(EOS_HP2P, EOS_NotificationId),
    EOS_P2P_AddNotifyPeerConnectionInterrupted: unsafe extern "C" fn(EOS_HP2P, *const EOS_P2P_AddNotifyPeerConnectionInterruptedOptions, *mut c_void, EOS_P2P_OnPeerConnectionInterruptedCallback) -> EOS_NotificationId,
    EOS_P2P_RemoveNotifyPeerConnectionInterrupted: unsafe extern "C" fn(EOS_HP2P, EOS_NotificationId),
    EOS_P2P_AddNotifyPeerConnectionClosed: unsafe extern "C" fn(EOS_HP2P, *const EOS_P2P_AddNotifyPeerConnectionClosedOptions, *mut c_void, EOS_P2P_OnRemoteConnectionClosedCallback) -> EOS_NotificationId,
    EOS_P2P_RemoveNotifyPeerConnectionClosed: unsafe extern "C" fn(EOS_HP2P, EOS_NotificationId),
    EOS_P2P_AcceptConnection: unsafe extern "C" fn(EOS_HP2P, *const EOS_P2P_AcceptConnectionOptions) -> EOS_EResult,
    EOS_P2P_CloseConnections: unsafe extern "C" fn(EOS_HP2P, *const EOS_P2P_CloseConnectionsOptions) -> EOS_EResult,
}

#[path = "config.rs"]
mod config;
pub use config::Config;

impl Config {
    pub fn has_embedded() -> bool {
        !crate::release::EOS_CONFIG.is_empty()
    }

    pub fn embedded() -> Result<Self> {
        ensure!(
            Self::has_embedded(),
            "This executable has no embedded EOS configuration. For source builds, run from the checkout with --eos-config .eos/config.json; for tester distributions, rebuild with cargo xtask dist --eos-config FILE"
        );
        let config = Self::decode(crate::release::EOS_CONFIG)?;
        config.validate_for_distribution()?;
        Ok(config)
    }
}

/// Only explicitly selected metadata is reported; never raw SDK logs or credentials.
#[derive(Clone, Default, Serialize)]
pub struct Diagnostics {
    pub lobby: Option<lobby::Diagnostics>,
    pub timing: Timing,
    pub phase: &'static str,
    pub sdk_version: String,
    pub network: Option<&'static str>,
    pub last_network: Option<&'static str>,
    pub p2p_log: Option<p2p_log::Stats>,
    pub requests: u64,
    pub ignored_events: u64,
    pub established: u64,
    pub interruptions: u64,
    pub close_reason: Option<&'static str>,
    pub close_reason_code: Option<EOS_EConnectionClosedReason>,
    pub packets_queued: u64,
    pub packets_received: u64,
    pub send_backpressure: u64,
    pub incoming_queue_full_events: u64,
    pub incoming_queue_overflow_bytes: Option<u32>,
    pub incoming_queue_limit_bytes: Option<u64>,
    pub incoming_queue_packets: Option<u64>,
    pub incoming_queue_bytes: Option<u64>,
    pub outgoing_queue_packets: Option<u64>,
    pub outgoing_queue_bytes: Option<u64>,
    pub queue_query_error: Option<EOS_EResult>,
}

#[derive(Default)]
struct Callbacks {
    auth: Option<(EOS_EResult, EOS_EpicAccountId)>,
    multiple: Option<std::collections::BTreeMap<usize, lobby::Peer>>,
    lobby_requests: lobby::Requests,
    timeline: timing::Timeline,
    device: Option<EOS_EResult>,
    login: Option<(EOS_EResult, EOS_ProductUserId, EOS_ContinuanceToken)>,
    created: Option<(EOS_EResult, EOS_ProductUserId)>,
    expected_peer: EOS_ProductUserId,
    local_user: EOS_ProductUserId,
    accept_pending: bool,
    network: Option<EOS_ENetworkConnectionType>,
    diagnostics: Diagnostics,
    socket: Option<EOS_P2P_SocketId>,
    allow_incoming: bool,
    refresh_login: bool,
}
unsafe extern "C" fn auth_done(info: *const EOS_Auth_LoginCallbackInfo) {
    unsafe {
        let info = &*info;
        (*(info.ClientData as *mut Callbacks)).auth = Some((info.ResultCode, info.LocalUserId));
    }
}
impl Callbacks {
    // SAFETY: a non-null socket pointer must be valid for this callback invocation.
    unsafe fn selected(
        &mut self,
        local: EOS_ProductUserId,
        peer: EOS_ProductUserId,
        socket: *const EOS_P2P_SocketId,
    ) -> bool {
        let matches = self.multiple.as_ref().map_or(
            !self.expected_peer.is_null() && peer == self.expected_peer,
            |peers| peers.contains_key(&(peer as usize)),
        ) && local == self.local_user
            && !socket.is_null()
            && unsafe { same_socket(&*socket, &self.socket.unwrap_or_else(socket_id)) };
        if !matches {
            self.diagnostics.ignored_events = self.diagnostics.ignored_events.saturating_add(1);
        }
        matches
    }
}
unsafe extern "C" fn device_done(info: *const EOS_Connect_CreateDeviceIdCallbackInfo) {
    // SDK supplies a valid info pointer and the stable ClientData supplied below.
    unsafe {
        let info = &*info;
        let state = &mut *(info.ClientData as *mut Callbacks);
        state
            .timeline
            .record("device_callback", json!({"result_code":info.ResultCode}));
        state.device = Some(info.ResultCode);
    }
}
unsafe extern "C" fn login_done(info: *const EOS_Connect_LoginCallbackInfo) {
    unsafe {
        let info = &*info;
        (*(info.ClientData as *mut Callbacks))
            .timeline
            .record("login_callback", json!({"result_code":info.ResultCode}));
        (*(info.ClientData as *mut Callbacks)).login =
            Some((info.ResultCode, info.LocalUserId, info.ContinuanceToken));
    }
}
unsafe extern "C" fn user_done(info: *const EOS_Connect_CreateUserCallbackInfo) {
    unsafe {
        let info = &*info;
        (*(info.ClientData as *mut Callbacks)).created = Some((info.ResultCode, info.LocalUserId));
    }
}
unsafe extern "C" fn auth_expiring(info: *const EOS_Connect_AuthExpirationCallbackInfo) {
    unsafe {
        let info = &*info;
        let state = &mut *(info.ClientData as *mut Callbacks);
        if info.LocalUserId == state.local_user {
            state.refresh_login = true;
        }
    }
}
unsafe extern "C" fn connected(info: *const EOS_P2P_OnPeerConnectionEstablishedInfo) {
    unsafe {
        let info = &*info;
        let state = &mut *(info.ClientData as *mut Callbacks);
        let matched = state.selected(info.LocalUserId, info.RemoteUserId, info.SocketId);
        state.timeline.record(
            "established_callback",
            json!({"matched":matched,"network":network_name(info.NetworkType),"network_code":info.NetworkType,"connection_type_code":info.ConnectionType}),
        );
        if matched {
            if let Some(peers) = &mut state.multiple {
                let peer = peers.get_mut(&(info.RemoteUserId as usize)).unwrap();
                peer.diagnostics.network = Some(network_name(info.NetworkType));
                peer.diagnostics.last_network = peer.diagnostics.network;
                peer.diagnostics.established += 1;
                peer.diagnostics.phase = "connected";
                return;
            }
            state.network = Some(info.NetworkType);
            state.diagnostics.last_network = Some(network_name(info.NetworkType));
            state.diagnostics.established = state.diagnostics.established.saturating_add(1);
            state.diagnostics.phase = "connected";
        }
    }
}
unsafe extern "C" fn incoming_queue_full(info: *const EOS_P2P_OnIncomingPacketQueueFullInfo) {
    unsafe {
        let info = &*info;
        let state = &mut *(info.ClientData as *mut Callbacks);
        if !state.local_user.is_null() && info.OverflowPacketLocalUserId == state.local_user {
            let diagnostics = &mut state.diagnostics;
            diagnostics.incoming_queue_full_events =
                diagnostics.incoming_queue_full_events.saturating_add(1);
            diagnostics.incoming_queue_overflow_bytes = Some(info.OverflowPacketSizeBytes);
            diagnostics.incoming_queue_limit_bytes = Some(info.PacketQueueMaxSizeBytes);
        }
    }
}
unsafe extern "C" fn requested(info: *const EOS_P2P_OnIncomingConnectionRequestInfo) {
    unsafe {
        let info = &*info;
        let state = &mut *(info.ClientData as *mut Callbacks);
        // Hosting listens on a fresh, unguessable invitation socket. Select only
        // its first requesting EOS identity; never accept other sockets/peers.
        if state.multiple.is_none()
            && state.allow_incoming
            && state.expected_peer.is_null()
            && !info.RemoteUserId.is_null()
            && info.LocalUserId == state.local_user
            && !info.SocketId.is_null()
            && same_socket(&*info.SocketId, &state.socket.unwrap_or_else(socket_id))
        {
            state.expected_peer = info.RemoteUserId;
            state.allow_incoming = false;
        }
        let matched = state.selected(info.LocalUserId, info.RemoteUserId, info.SocketId);
        state.timeline.record("request_callback", json!({
            "matched":matched,
            "local_matches":info.LocalUserId == state.local_user,
            "peer_matches":!state.expected_peer.is_null() && info.RemoteUserId == state.expected_peer,
            "socket_matches":!info.SocketId.is_null() && same_socket(&*info.SocketId, &state.socket.unwrap_or_else(socket_id))
        }));
        if !matched
            && state.multiple.is_some()
            && !info.RemoteUserId.is_null()
            && info.RemoteUserId != state.local_user
            && info.LocalUserId == state.local_user
            && !info.SocketId.is_null()
            && same_socket(&*info.SocketId, &state.socket.unwrap_or_else(socket_id))
        {
            state
                .lobby_requests
                .remember(info.RemoteUserId as usize, std::time::Instant::now());
            state
                .timeline
                .record("request_awaiting_membership", json!({}));
        }
        if matched {
            if let Some(peers) = &mut state.multiple {
                let peer = peers.get_mut(&(info.RemoteUserId as usize)).unwrap();
                peer.accept = true;
                peer.diagnostics.requests += 1;
                return;
            }
            state.accept_pending = true;
            state.timeline.record("accept_queued", json!({}));
            state.diagnostics.requests = state.diagnostics.requests.saturating_add(1);
        }
    }
}
unsafe extern "C" fn interrupted(info: *const EOS_P2P_OnPeerConnectionInterruptedInfo) {
    unsafe {
        let info = &*info;
        let state = &mut *(info.ClientData as *mut Callbacks);
        let matched = state.selected(info.LocalUserId, info.RemoteUserId, info.SocketId);
        state
            .timeline
            .record("interrupted_callback", json!({"matched":matched}));
        if matched {
            if let Some(peers) = &mut state.multiple {
                let peer = peers.get_mut(&(info.RemoteUserId as usize)).unwrap();
                peer.diagnostics.network = None;
                peer.diagnostics.interruptions += 1;
                peer.diagnostics.phase = "interrupted";
                return;
            }
            state.network = None;
            state.diagnostics.interruptions = state.diagnostics.interruptions.saturating_add(1);
            state.diagnostics.phase = "interrupted";
        }
    }
}
unsafe extern "C" fn closed(info: *const EOS_P2P_OnRemoteConnectionClosedInfo) {
    unsafe {
        let info = &*info;
        let state = &mut *(info.ClientData as *mut Callbacks);
        let matched = state.selected(info.LocalUserId, info.RemoteUserId, info.SocketId);
        state.timeline.record("closed_callback", json!({"matched":matched,"reason":close_reason(info.Reason),"reason_code":info.Reason,"accept_pending":state.accept_pending}));
        if matched {
            if let Some(peers) = &mut state.multiple {
                // close_peer removes the old member before asking EOS to close.
                // A delayed local-close notification can therefore only match a
                // replacement entry; it must not fail that returning member.
                if info.Reason == EOS_EConnectionClosedReason_EOS_CCR_ClosedByLocalUser {
                    return;
                }
                let peer = peers.get_mut(&(info.RemoteUserId as usize)).unwrap();
                peer.diagnostics.network = None;
                peer.diagnostics.close_reason = Some(close_reason(info.Reason));
                peer.diagnostics.close_reason_code = Some(info.Reason);
                peer.diagnostics.phase = "closed";
                return;
            }
            state.network = None;
            state.diagnostics.close_reason_code = Some(info.Reason);
            state.diagnostics.close_reason = Some(close_reason(info.Reason));
            state.diagnostics.phase = "closed";
        }
    }
}
fn close_reason(reason: EOS_EConnectionClosedReason) -> &'static str {
    // Numeric values from eos_p2p_types.h; retain unknown future codes too.
    match reason {
        0 => "Unknown",
        1 => "ClosedByLocalUser",
        2 => "ClosedByPeer",
        3 => "TimedOut",
        4 => "TooManyConnections",
        5 => "InvalidMessage",
        6 => "InvalidData",
        7 => "ConnectionFailed",
        8 => "ConnectionClosed",
        9 => "NegotiationFailed",
        10 => "UnexpectedError",
        11 => "ConnectionIgnored",
        _ => "Unrecognized",
    }
}

pub struct Client {
    developer_auth: bool,
    api: Arc<Api>,
    p2p_log: Option<p2p_log::Log>,
    platform: EOS_HPlatform,
    connect: EOS_HConnect,
    p2p: EOS_HP2P,
    local: EOS_ProductUserId,
    peer: EOS_ProductUserId,
    socket: EOS_P2P_SocketId,
    state: Box<Callbacks>,
    notification: EOS_NotificationId,
    request_notification: EOS_NotificationId,
    interrupted_notification: EOS_NotificationId,
    closed_notification: EOS_NotificationId,
    auth_notification: EOS_NotificationId,
    queue_full_notification: EOS_NotificationId,
    // Keep all option strings alive through shutdown, including asynchronous login.
    strings: Vec<CString>,
    _instance: MutexGuard<'static, ()>,
    _single_thread: PhantomData<Rc<()>>,
}
impl Client {
    /// Must only receive an explicitly selected, trusted Epic SDK library path.
    pub fn open(library: &Path, config: Config, cache: &Path, force_relay: bool) -> Result<Self> {
        Self::open_socket(
            library,
            config,
            cache,
            force_relay,
            "ReverseRallyProbe1",
            false,
        )
    }
    pub fn open_socket(
        library: &Path,
        config: Config,
        cache: &Path,
        force_relay: bool,
        name: &str,
        listen: bool,
    ) -> Result<Self> {
        ensure!(
            !name.is_empty() && name.len() <= 32 && name.bytes().all(|b| b.is_ascii_alphanumeric()),
            "Invalid EOS socket name"
        );
        let mut socket = EOS_P2P_SocketId {
            ApiVersion: EOS_P2P_SOCKETID_API_LATEST as i32,
            ..Default::default()
        };
        for (out, byte) in socket.SocketName.iter_mut().zip(name.bytes()) {
            *out = byte as c_char;
        }
        let instance = INSTANCE
            .try_lock()
            .map_err(|_| anyhow::anyhow!("An EOS instance is already active"))?;
        ensure!(
            library.is_absolute() && library.is_file(),
            "--sdk-library must be an absolute path to the Epic SDK binary"
        );
        std::fs::create_dir_all(cache).context("Create EOS cache directory")?;
        let cache = std::fs::canonicalize(cache)?;
        let cache = cache.to_str().context("EOS cache path must be UTF-8")?;
        // Windows canonicalization adds the verbatim prefix; SDK cache paths use
        // ordinary UTF-8 platform paths. Preserve UNC roots if one was supplied.
        let cache = if let Some(unc) = cache.strip_prefix(r"\\?\UNC\") {
            format!(r"\\{unc}")
        } else {
            cache.strip_prefix(r"\\?\").unwrap_or(cache).to_owned()
        };
        let developer_auth = config.developer_auth.is_some();
        let (auth_address, auth_credential) = config
            .developer_auth
            .map(|d| (d.address, d.credential))
            .unwrap_or_default();
        let strings = [
            config.product_id,
            config.sandbox_id,
            config.deployment_id,
            config.client_id,
            config.client_secret,
            cache,
            "ReverseRally probe".into(),
            auth_address,
            auth_credential,
            String::new(),
        ]
        .into_iter()
        .map(CString::new)
        .collect::<std::result::Result<Vec<_>, _>>()?;
        let library = std::fs::canonicalize(library)?;
        // Keep the initialized SDK/library alive across platform releases. EOS
        // forbids calls after Shutdown, including another Initialize on macOS.
        let api = RUNTIME.lock().unwrap().acquire(&library, || {
            // SAFETY: signatures match eos-sys; the runtime retains the library.
            let api = unsafe { Api::load(&library)? };
            let init = EOS_InitializeOptions {
                ApiVersion: EOS_INITIALIZE_API_LATEST as i32,
                ProductName: c"ReverseRally probe".as_ptr(),
                ProductVersion: c"0.1".as_ptr(),
                ..Default::default()
            };
            let result = unsafe { (api.EOS_Initialize)(&init) };
            ensure!(
                result == EOS_EResult_EOS_Success,
                "EOS_Initialize failed ({result})"
            );
            Ok(api)
        })?;
        // Every later early return releases this platform, not the global SDK.
        let mut client = Self {
            developer_auth,
            api,
            p2p_log: None,
            platform: ptr::null_mut(),
            connect: ptr::null_mut(),
            p2p: ptr::null_mut(),
            local: ptr::null_mut(),
            peer: ptr::null_mut(),
            socket,
            state: Box::new(Callbacks {
                socket: Some(socket),
                allow_incoming: listen,
                ..Default::default()
            }),
            notification: 0,
            request_notification: 0,
            interrupted_notification: 0,
            closed_notification: 0,
            auth_notification: 0,
            queue_full_notification: 0,
            strings,
            _instance: instance,
            _single_thread: PhantomData,
        };
        let options = EOS_Platform_Options {
            ApiVersion: EOS_PLATFORM_OPTIONS_API_LATEST as i32,
            ProductId: client.strings[0].as_ptr(),
            SandboxId: client.strings[1].as_ptr(),
            DeploymentId: client.strings[2].as_ptr(),
            ClientCredentials: EOS_Platform_ClientCredentials {
                ClientId: client.strings[3].as_ptr(),
                ClientSecret: client.strings[4].as_ptr(),
            },
            CacheDirectory: client.strings[5].as_ptr(),
            Flags: (EOS_PF_DISABLE_OVERLAY | EOS_PF_DISABLE_SOCIAL_OVERLAY) as u64,
            TickBudgetInMilliseconds: 2,
            ..Default::default()
        };
        client.platform = unsafe { (client.api.EOS_Platform_Create)(&options) };
        ensure!(
            !client.platform.is_null(),
            "EOS_Platform_Create failed; check product configuration"
        );
        client.connect = unsafe { (client.api.EOS_Platform_GetConnectInterface)(client.platform) };
        client.p2p = unsafe { (client.api.EOS_Platform_GetP2PInterface)(client.platform) };
        ensure!(
            !client.connect.is_null() && !client.p2p.is_null(),
            "EOS interfaces unavailable"
        );
        client.check(
            unsafe {
                (client.api.EOS_P2P_SetRelayControl)(
                    client.p2p,
                    &EOS_P2P_SetRelayControlOptions {
                        ApiVersion: EOS_P2P_SETRELAYCONTROL_API_LATEST as i32,
                        RelayControl: if force_relay {
                            EOS_ERelayControl_EOS_RC_ForceRelays
                        } else {
                            EOS_ERelayControl_EOS_RC_AllowRelays
                        },
                    },
                )
            },
            "Set relay mode",
        )?;
        client.check(
            unsafe {
                (client.api.EOS_P2P_SetPacketQueueSize)(
                    client.p2p,
                    &EOS_P2P_SetPacketQueueSizeOptions {
                        ApiVersion: EOS_P2P_SETPACKETQUEUESIZE_API_LATEST as i32,
                        // A startup checkpoint can arrive in a burst before
                        // the main thread drains it. Keep this bounded, with
                        // room beyond an 8 MiB snapshot plus fragment metadata.
                        IncomingPacketQueueMaxSizeBytes: 16 * 1024 * 1024,
                        OutgoingPacketQueueMaxSizeBytes: 256 * 1024,
                    },
                )
            },
            "Bound SDK packet queues",
        )?;
        client.state.diagnostics.phase = "creating_device_identity";
        client.state.diagnostics.sdk_version = client.version();
        eprintln!(
            "EOS authentication: {}",
            if developer_auth {
                "Developer Authentication Tool"
            } else {
                "creating device identity"
            }
        );
        let data = client.context();
        client.queue_full_notification = unsafe {
            (client.api.EOS_P2P_AddNotifyIncomingPacketQueueFull)(
                client.p2p,
                &EOS_P2P_AddNotifyIncomingPacketQueueFullOptions {
                    ApiVersion: EOS_P2P_ADDNOTIFYINCOMINGPACKETQUEUEFULL_API_LATEST as i32,
                },
                data,
                Some(incoming_queue_full),
            )
        };
        ensure!(
            client.queue_full_notification != 0,
            "Could not register EOS receive queue notification"
        );
        if client.developer_auth {
            client.start_developer_login();
        } else {
            unsafe {
                (client.api.EOS_Connect_CreateDeviceId)(
                    client.connect,
                    &EOS_Connect_CreateDeviceIdOptions {
                        ApiVersion: EOS_CONNECT_CREATEDEVICEID_API_LATEST as i32,
                        DeviceModel: c"ReverseRally desktop probe".as_ptr(),
                    },
                    data,
                    Some(device_done),
                );
            }
        }
        Ok(client)
    }
    fn context(&mut self) -> *mut c_void {
        (&mut *self.state as *mut Callbacks).cast()
    }
    fn start_developer_login(&mut self) {
        let auth = unsafe { (self.api.EOS_Platform_GetAuthInterface)(self.platform) };
        let credentials = EOS_Auth_Credentials {
            ApiVersion: EOS_AUTH_CREDENTIALS_API_LATEST as i32,
            Id: self.strings[7].as_ptr(),
            Token: self.strings[8].as_ptr(),
            Type: EOS_ELoginCredentialType_EOS_LCT_Developer,
            ..Default::default()
        };
        let data = self.context();
        self.state.diagnostics.phase = "developer_auth";
        unsafe {
            (self.api.EOS_Auth_Login)(
                auth,
                &EOS_Auth_LoginOptions {
                    ApiVersion: EOS_AUTH_LOGIN_API_LATEST as i32,
                    Credentials: &credentials,
                    ScopeFlags: EOS_EAuthScopeFlags_EOS_AS_BasicProfile,
                    ..Default::default()
                },
                data,
                Some(auth_done),
            );
        }
    }
    fn check(&self, result: EOS_EResult, action: &str) -> Result<()> {
        if result != EOS_EResult_EOS_Success {
            let name = unsafe { CStr::from_ptr((self.api.EOS_EResult_ToString)(result)) }
                .to_string_lossy();
            anyhow::bail!("{action}: {name}");
        }
        Ok(())
    }
    pub fn version(&self) -> String {
        unsafe { CStr::from_ptr((self.api.EOS_GetVersion)()) }
            .to_string_lossy()
            .into_owned()
    }
    pub fn tick(&mut self) -> Result<()> {
        self.state.timeline.tick_start();
        unsafe {
            (self.api.EOS_Platform_Tick)(self.platform);
        }
        self.state.timeline.tick_end();
        ensure!(
            self.state.diagnostics.incoming_queue_full_events == 0,
            "EOS incoming packet queue overflow: {} events, limit {:?} bytes, last overflowing packet {:?} bytes, network {:?}; reliable fragments may have been discarded",
            self.state.diagnostics.incoming_queue_full_events,
            self.state.diagnostics.incoming_queue_limit_bytes,
            self.state.diagnostics.incoming_queue_overflow_bytes,
            self.state.diagnostics.last_network
        );
        if let Some(reason) = self.state.diagnostics.close_reason_code {
            self.state.timeline.record(
                "tick_close_error",
                json!({"accept_pending":self.state.accept_pending}),
            );
            anyhow::bail!(
                "EOS peer connection closed: {} ({reason})",
                close_reason(reason)
            );
        }
        if std::mem::take(&mut self.state.accept_pending) {
            self.peer = self.state.expected_peer;
            eprintln!("EOS incoming connection request: selected peer; accepting");
            self.accept_selected()?;
        }
        let device = self.state.device.take();
        let refresh = std::mem::take(&mut self.state.refresh_login);
        if refresh && self.developer_auth {
            self.start_developer_login();
        }
        let auth = self.state.auth.take();
        let auth_ready = auth.is_some();
        if let Some((result, account)) = auth {
            self.check(result, "Developer Auth Tool login (check running tool and Epic Account Services client configuration)")?;
            let handle = unsafe { (self.api.EOS_Platform_GetAuthInterface)(self.platform) };
            let mut token = ptr::null_mut();
            self.check(
                unsafe {
                    (self.api.EOS_Auth_CopyIdToken)(
                        handle,
                        &EOS_Auth_CopyIdTokenOptions {
                            ApiVersion: EOS_AUTH_COPYIDTOKEN_API_LATEST as i32,
                            AccountId: account,
                        },
                        &mut token,
                    )
                },
                "Copy developer identity token",
            )?;
            ensure!(!token.is_null(), "Missing developer identity token");
            let jwt = unsafe {
                (!(*token).JsonWebToken.is_null())
                    .then(|| CStr::from_ptr((*token).JsonWebToken).to_owned())
            };
            unsafe {
                (self.api.EOS_Auth_IdToken_Release)(token);
            }
            self.strings[9] = jwt.context("Missing developer identity JWT")?;
        }
        if device.is_some() || (refresh && !self.developer_auth) || auth_ready {
            if let Some(result) = device {
                eprintln!("EOS device identity callback: result={result}");
                if result != EOS_EResult_EOS_DuplicateNotAllowed {
                    self.check(result, "Create device identity")?;
                }
            }
            let credentials = EOS_Connect_Credentials {
                ApiVersion: EOS_CONNECT_CREDENTIALS_API_LATEST as i32,
                Type: if self.developer_auth {
                    EOS_EExternalCredentialType_EOS_ECT_EPIC_ID_TOKEN
                } else {
                    EOS_EExternalCredentialType_EOS_ECT_DEVICEID_ACCESS_TOKEN
                },
                Token: if self.developer_auth {
                    self.strings[9].as_ptr()
                } else {
                    ptr::null()
                },
            };
            let user = EOS_Connect_UserLoginInfo {
                ApiVersion: EOS_CONNECT_USERLOGININFO_API_LATEST as i32,
                DisplayName: self.strings[6].as_ptr(),
                ..Default::default()
            };
            let options = EOS_Connect_LoginOptions {
                ApiVersion: EOS_CONNECT_LOGIN_API_LATEST as i32,
                Credentials: &credentials,
                UserLoginInfo: if self.developer_auth {
                    ptr::null()
                } else {
                    &user
                },
            };
            let data = self.context();
            self.state.diagnostics.phase = "connect_login";
            eprintln!("EOS authentication: Connect login");
            unsafe {
                (self.api.EOS_Connect_Login)(self.connect, &options, data, Some(login_done));
            }
        }
        if let Some((result, user, token)) = self.state.login.take() {
            eprintln!("EOS Connect login callback: result={result}");
            if result == EOS_EResult_EOS_InvalidUser {
                ensure!(
                    self.local.is_null(),
                    "EOS identity changed during authentication refresh"
                );
                ensure!(!token.is_null(), "Missing EOS user creation token");
                let data = self.context();
                self.state.diagnostics.phase = "creating_product_user";
                unsafe {
                    (self.api.EOS_Connect_CreateUser)(
                        self.connect,
                        &EOS_Connect_CreateUserOptions {
                            ApiVersion: EOS_CONNECT_CREATEUSER_API_LATEST as i32,
                            ContinuanceToken: token,
                        },
                        data,
                        Some(user_done),
                    );
                }
            } else {
                self.check(result, "EOS Connect login")?;
                self.logged_in(user)?;
            }
        }
        if let Some((result, user)) = self.state.created.take() {
            eprintln!("EOS product user callback: result={result}");
            self.check(result, "Create EOS product user")?;
            self.logged_in(user)?;
        }
        Ok(())
    }
    fn logged_in(&mut self, user: EOS_ProductUserId) -> Result<()> {
        ensure!(
            !user.is_null() && unsafe { (self.api.EOS_ProductUserId_IsValid)(user) } != 0,
            "Invalid local EOS user"
        );
        if !self.local.is_null() {
            ensure!(
                user == self.local,
                "EOS identity changed during authentication refresh"
            );
            self.state.diagnostics.phase = if self.network().is_some() {
                "connected"
            } else if self.has_peer() {
                "connecting"
            } else {
                "awaiting_peer"
            };
            return Ok(());
        }
        self.local = user;
        self.state.local_user = user;
        let data = self.context();
        self.auth_notification = unsafe {
            (self.api.EOS_Connect_AddNotifyAuthExpiration)(
                self.connect,
                &EOS_Connect_AddNotifyAuthExpirationOptions {
                    ApiVersion: EOS_CONNECT_ADDNOTIFYAUTHEXPIRATION_API_LATEST as i32,
                },
                data,
                Some(auth_expiring),
            )
        };
        ensure!(
            self.auth_notification != 0,
            "Could not register EOS authentication refresh"
        );
        self.subscribe_socket()
    }
    fn subscribe_socket(&mut self) -> Result<()> {
        let user = self.local;
        let data = self.context();
        // The SDK silently ignores incoming requests without a request listener,
        // even when the sender uses SendPacket's automatic acceptance.
        self.request_notification = unsafe {
            (self.api.EOS_P2P_AddNotifyPeerConnectionRequest)(
                self.p2p,
                &EOS_P2P_AddNotifyPeerConnectionRequestOptions {
                    ApiVersion: EOS_P2P_ADDNOTIFYPEERCONNECTIONREQUEST_API_LATEST as i32,
                    LocalUserId: user,
                    SocketId: &self.socket,
                },
                data,
                Some(requested),
            )
        };
        ensure!(
            self.request_notification != 0,
            "Could not register EOS request notification"
        );
        self.closed_notification = unsafe {
            (self.api.EOS_P2P_AddNotifyPeerConnectionClosed)(
                self.p2p,
                &EOS_P2P_AddNotifyPeerConnectionClosedOptions {
                    ApiVersion: EOS_P2P_ADDNOTIFYPEERCONNECTIONCLOSED_API_LATEST as i32,
                    LocalUserId: user,
                    SocketId: &self.socket,
                },
                data,
                Some(closed),
            )
        };
        ensure!(
            self.closed_notification != 0,
            "Could not register EOS closed notification"
        );
        self.interrupted_notification = unsafe {
            (self.api.EOS_P2P_AddNotifyPeerConnectionInterrupted)(
                self.p2p,
                &EOS_P2P_AddNotifyPeerConnectionInterruptedOptions {
                    ApiVersion: EOS_P2P_ADDNOTIFYPEERCONNECTIONINTERRUPTED_API_LATEST as i32,
                    LocalUserId: user,
                    SocketId: &self.socket,
                },
                data,
                Some(interrupted),
            )
        };
        ensure!(
            self.interrupted_notification != 0,
            "Could not register EOS interruption notification"
        );
        self.notification = unsafe {
            (self.api.EOS_P2P_AddNotifyPeerConnectionEstablished)(
                self.p2p,
                &EOS_P2P_AddNotifyPeerConnectionEstablishedOptions {
                    ApiVersion: EOS_P2P_ADDNOTIFYPEERCONNECTIONESTABLISHED_API_LATEST as i32,
                    LocalUserId: user,
                    SocketId: &self.socket,
                },
                data,
                Some(connected),
            )
        };
        ensure!(
            self.notification != 0,
            "Could not register EOS connection notification"
        );
        self.state.diagnostics.phase = "awaiting_peer";
        eprintln!("EOS P2P listeners registered: request, established, interrupted, closed");
        self.state
            .timeline
            .record("listeners_registered", json!({}));
        Ok(())
    }
    pub fn local_id(&self) -> Result<Option<String>> {
        if self.local.is_null() {
            return Ok(None);
        }
        let mut bytes = [0; 128];
        let mut len = bytes.len() as i32;
        self.check(
            unsafe {
                (self.api.EOS_ProductUserId_ToString)(self.local, bytes.as_mut_ptr(), &mut len)
            },
            "Read local user ID",
        )?;
        Ok(Some(
            unsafe { CStr::from_ptr(bytes.as_ptr()) }
                .to_str()?
                .to_owned(),
        ))
    }
    pub fn set_peer(&mut self, peer: &str) -> Result<()> {
        ensure!(
            !self.local.is_null() && self.peer.is_null(),
            "Peer requires a logged-in, unpaired probe"
        );
        ensure!(
            peer.len() == 32 && peer.bytes().all(|b| b.is_ascii_hexdigit()),
            "Peer must be a 32-digit EOS Product User ID"
        );
        let peer = CString::new(peer)?;
        let peer = unsafe { (self.api.EOS_ProductUserId_FromString)(peer.as_ptr()) };
        ensure!(
            !peer.is_null() && unsafe { (self.api.EOS_ProductUserId_IsValid)(peer) } != 0,
            "Invalid peer ID"
        );
        ensure!(
            peer != self.local,
            "Peer is this same device identity; use another device or OS account"
        );
        self.peer = peer;
        self.state.expected_peer = peer;
        self.state.diagnostics.phase = "connecting";
        self.state.timeline.record("peer_selected", json!({}));
        self.accept_selected()
    }
    fn accept_selected(&mut self) -> Result<()> {
        ensure!(!self.peer.is_null(), "Select a peer before accepting");
        self.state.timeline.accept_attempt();
        let result = unsafe {
            (self.api.EOS_P2P_AcceptConnection)(
                self.p2p,
                &EOS_P2P_AcceptConnectionOptions {
                    ApiVersion: EOS_P2P_ACCEPTCONNECTION_API_LATEST as i32,
                    LocalUserId: self.local,
                    RemoteUserId: self.peer,
                    SocketId: &self.socket,
                },
            )
        };
        self.state.timeline.accept_return(result);
        self.check(result, "Accept selected EOS peer")
    }
    /// The caller supplies a fresh, private diagnostic file, never an invitation file.
    pub fn retain_timeline(&mut self, file: std::fs::File) {
        self.state.timeline.attach(file);
    }
    /// Probe-only opt-in local text; no raw log messages enter Diagnostics.
    pub fn retain_p2p_log(&mut self, file: std::fs::File) -> Result<()> {
        ensure!(self.p2p_log.is_none(), "P2P logging already enabled");
        self.p2p_log = Some(unsafe { p2p_log::Log::start(&self.api._library, file)? });
        Ok(())
    }
    pub fn probe_port(&mut self, port: u16) -> Result<()> {
        ensure!(
            port != 0 && self.local.is_null(),
            "Set probe port before login"
        );
        self.check(
            unsafe {
                (self.api.EOS_P2P_SetPortRange)(
                    self.p2p,
                    &EOS_P2P_SetPortRangeOptions {
                        ApiVersion: EOS_P2P_SETPORTRANGE_API_LATEST as i32,
                        Port: port,
                        MaxAdditionalPortsToTry: 0,
                    },
                )
            },
            "Set diagnostic probe port",
        )?;
        self.state
            .timeline
            .record("probe_port", json!({"port":port}));
        Ok(())
    }
    pub fn diagnostic_context(
        &mut self,
        graphical: bool,
        focused: Option<bool>,
        minimized: Option<bool>,
        racing: bool,
    ) {
        self.state.timeline.record(
            "caller_context",
            json!({"graphical":graphical,"focused":focused,"minimized":minimized,"stage":if !graphical {"headless"} else if racing {"race"} else {"menu_or_loading"},"phase":self.state.diagnostics.phase}),
        );
    }
    pub fn phase(&self) -> &'static str {
        self.state.diagnostics.phase
    }
    pub fn diagnostic_failure(&mut self) {
        self.state.timeline.record("service_error", json!({"phase":self.state.diagnostics.phase,"accept_pending":self.state.accept_pending}));
    }
    pub fn network(&self) -> Option<&'static str> {
        self.state.network.map(network_name)
    }
    pub fn has_peer(&self) -> bool {
        !self.peer.is_null()
    }
    pub fn outgoing_empty(&self) -> Result<bool> {
        let mut info = EOS_P2P_PacketQueueInfo::default();
        self.check(
            unsafe {
                (self.api.EOS_P2P_GetPacketQueueInfo)(
                    self.p2p,
                    &EOS_P2P_GetPacketQueueInfoOptions {
                        ApiVersion: EOS_P2P_GETPACKETQUEUEINFO_API_LATEST as i32,
                    },
                    &mut info,
                )
            },
            "Read EOS queue state",
        )?;
        Ok(info.OutgoingPacketQueueCurrentPacketCount == 0)
    }
    pub fn diagnostics(&self) -> Diagnostics {
        let mut diagnostics = self.state.diagnostics.clone();
        diagnostics.timing = self.state.timeline.snapshot();
        diagnostics.network = self.network();
        diagnostics.p2p_log = self.p2p_log.as_ref().map(p2p_log::Log::stats);
        let mut queue = EOS_P2P_PacketQueueInfo::default();
        let result = unsafe {
            (self.api.EOS_P2P_GetPacketQueueInfo)(
                self.p2p,
                &EOS_P2P_GetPacketQueueInfoOptions {
                    ApiVersion: EOS_P2P_GETPACKETQUEUEINFO_API_LATEST as i32,
                },
                &mut queue,
            )
        };
        if result == EOS_EResult_EOS_Success {
            diagnostics.incoming_queue_packets = Some(queue.IncomingPacketQueueCurrentPacketCount);
            diagnostics.incoming_queue_bytes = Some(queue.IncomingPacketQueueCurrentSizeBytes);
            diagnostics.incoming_queue_limit_bytes = Some(queue.IncomingPacketQueueMaxSizeBytes);
            diagnostics.outgoing_queue_packets = Some(queue.OutgoingPacketQueueCurrentPacketCount);
            diagnostics.outgoing_queue_bytes = Some(queue.OutgoingPacketQueueCurrentSizeBytes);
        } else {
            diagnostics.queue_query_error = Some(result);
        }
        diagnostics
    }
    /// False is SDK backpressure: retry the same fragment after Tick.
    pub fn send(&mut self, channel: u8, bytes: &[u8]) -> Result<bool> {
        ensure!(!self.peer.is_null(), "Select a peer before sending");
        ensure!(
            !bytes.is_empty() && bytes.len() <= EOS_P2P_MAX_PACKET_SIZE as usize,
            "EOS packet exceeds limit"
        );
        let result = unsafe {
            (self.api.EOS_P2P_SendPacket)(
                self.p2p,
                &EOS_P2P_SendPacketOptions {
                    ApiVersion: EOS_P2P_SENDPACKET_API_LATEST as i32,
                    LocalUserId: self.local,
                    RemoteUserId: self.peer,
                    SocketId: &self.socket,
                    Channel: channel,
                    DataLengthBytes: bytes.len() as u32,
                    Data: bytes.as_ptr().cast(),
                    bAllowDelayedDelivery: 1,
                    Reliability: EOS_EPacketReliability_EOS_PR_ReliableOrdered,
                    // Selection/request handling explicitly accepts this peer.
                    bDisableAutoAcceptConnection: 1,
                },
            )
        };
        if result == EOS_EResult_EOS_LimitExceeded {
            self.state.diagnostics.send_backpressure =
                self.state.diagnostics.send_backpressure.saturating_add(1);
            return Ok(false);
        }
        self.check(result, "Send EOS packet")?;
        self.state.diagnostics.packets_queued =
            self.state.diagnostics.packets_queued.saturating_add(1);
        Ok(true)
    }
    pub fn receive(&mut self) -> Result<Option<(u8, Vec<u8>)>> {
        let mut bytes = [0; EOS_P2P_MAX_PACKET_SIZE as usize];
        let mut peer = ptr::null_mut();
        let mut socket = EOS_P2P_SocketId {
            ApiVersion: EOS_P2P_SOCKETID_API_LATEST as i32,
            ..Default::default()
        };
        let mut channel = 0;
        let mut length = 0;
        let result = unsafe {
            (self.api.EOS_P2P_ReceivePacket)(
                self.p2p,
                &EOS_P2P_ReceivePacketOptions {
                    ApiVersion: EOS_P2P_RECEIVEPACKET_API_LATEST as i32,
                    LocalUserId: self.local,
                    MaxDataSizeBytes: bytes.len() as u32,
                    RequestedChannel: ptr::null(),
                },
                &mut peer,
                &mut socket,
                &mut channel,
                bytes.as_mut_ptr().cast(),
                &mut length,
            )
        };
        if result == EOS_EResult_EOS_NotFound {
            return Ok(None);
        }
        self.check(result, "Receive EOS packet")?;
        ensure!(
            peer == self.peer && same_socket(&socket, &self.socket),
            "Unexpected EOS peer or socket"
        );
        ensure!(length as usize <= bytes.len(), "Invalid EOS packet length");
        self.state.diagnostics.packets_received =
            self.state.diagnostics.packets_received.saturating_add(1);
        Ok(Some((channel, bytes[..length as usize].to_vec())))
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        // State and strings remain live during release, including on timeout/error.
        unsafe {
            if self.auth_notification != 0 {
                (self.api.EOS_Connect_RemoveNotifyAuthExpiration)(
                    self.connect,
                    self.auth_notification,
                );
            }
            if !self.p2p.is_null() {
                if self.queue_full_notification != 0 {
                    (self.api.EOS_P2P_RemoveNotifyIncomingPacketQueueFull)(
                        self.p2p,
                        self.queue_full_notification,
                    );
                }
                if self.request_notification != 0 {
                    (self.api.EOS_P2P_RemoveNotifyPeerConnectionRequest)(
                        self.p2p,
                        self.request_notification,
                    );
                }
                if self.interrupted_notification != 0 {
                    (self.api.EOS_P2P_RemoveNotifyPeerConnectionInterrupted)(
                        self.p2p,
                        self.interrupted_notification,
                    );
                }
                if self.closed_notification != 0 {
                    (self.api.EOS_P2P_RemoveNotifyPeerConnectionClosed)(
                        self.p2p,
                        self.closed_notification,
                    );
                }
                if self.notification != 0 {
                    (self.api.EOS_P2P_RemoveNotifyPeerConnectionEstablished)(
                        self.p2p,
                        self.notification,
                    );
                }
                if !self.local.is_null() {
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
            if !self.platform.is_null() {
                (self.api.EOS_Platform_Release)(self.platform);
            }
            self.p2p_log.take();
        }
    }
}
const SOCKET_NAME: &[u8] = b"ReverseRallyProbe1";
fn network_name(n: EOS_ENetworkConnectionType) -> &'static str {
    if n == EOS_ENetworkConnectionType_EOS_NCT_DirectConnection {
        "direct"
    } else if n == EOS_ENetworkConnectionType_EOS_NCT_RelayedConnection {
        "relay"
    } else {
        "unknown"
    }
}

fn same_socket(socket: &EOS_P2P_SocketId, expected: &EOS_P2P_SocketId) -> bool {
    // Only the C string is significant; SDK callbacks need not zero its padding.
    let Some(end) = expected.SocketName.iter().position(|c| *c == 0) else {
        return false;
    };
    socket.SocketName[..=end] == expected.SocketName[..=end]
}

fn socket_id() -> EOS_P2P_SocketId {
    let mut socket = EOS_P2P_SocketId {
        ApiVersion: EOS_P2P_SOCKETID_API_LATEST as i32,
        ..Default::default()
    };
    for (out, byte) in socket.SocketName.iter_mut().zip(SOCKET_NAME) {
        *out = *byte as c_char;
    }
    socket
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_config_requires_device_identity_and_redacts_invalid_documents() {
        let mut value = json!({"product_id":"fixture", "sandbox_id":"fixture", "deployment_id":"fixture", "client_id":"fixture", "client_secret":"fixture-not-a-live-secret"});
        Config::decode(&serde_json::to_vec(&value).unwrap())
            .unwrap()
            .validate_for_distribution()
            .unwrap();
        value["developer_auth"] =
            json!({"address":"127.0.0.1:6547", "credential":"fixture-local-auth"});
        let config = Config::decode(&serde_json::to_vec(&value).unwrap()).unwrap();
        let error = config.validate_for_distribution().unwrap_err();
        assert!(error.to_string().contains("device identity"));
        assert!(!error.to_string().contains("fixture-local-auth"));
        value["unknown-fixture-secret"] = json!(true);
        let error = Config::decode(&serde_json::to_vec(&value).unwrap())
            .err()
            .unwrap();
        assert!(!error.to_string().contains("unknown-fixture-secret"));
    }

    #[test]
    fn lobby_callbacks_require_membership_and_isolate_peer_closure() {
        let local = ptr::without_provenance_mut(1);
        let first = ptr::without_provenance_mut(2);
        let second = ptr::without_provenance_mut(3);
        let stranger = ptr::without_provenance_mut(4);
        let socket = socket_id();
        let mut state = Callbacks {
            local_user: local,
            socket: Some(socket),
            allow_incoming: true,
            multiple: Some([(2, lobby::Peer::default()), (3, lobby::Peer::default())].into()),
            ..Default::default()
        };
        let context = (&mut state as *mut Callbacks).cast();
        for peer in [stranger, first, second] {
            unsafe {
                requested(&EOS_P2P_OnIncomingConnectionRequestInfo {
                    ClientData: context,
                    LocalUserId: local,
                    RemoteUserId: peer,
                    SocketId: &socket,
                });
            }
        }
        assert!(
            state.expected_peer.is_null(),
            "invitation possession must not replace authenticated membership"
        );
        assert_eq!(state.multiple.as_ref().unwrap().len(), 2);
        for peer in [first, second] {
            unsafe {
                connected(&EOS_P2P_OnPeerConnectionEstablishedInfo {
                    ClientData: context,
                    LocalUserId: local,
                    RemoteUserId: peer,
                    SocketId: &socket,
                    NetworkType: EOS_ENetworkConnectionType_EOS_NCT_DirectConnection,
                    ..Default::default()
                });
            }
        }
        unsafe {
            closed(&EOS_P2P_OnRemoteConnectionClosedInfo {
                ClientData: context,
                LocalUserId: local,
                RemoteUserId: first,
                SocketId: &socket,
                Reason: EOS_EConnectionClosedReason_EOS_CCR_ClosedByLocalUser,
            });
        }
        assert_eq!(
            state.multiple.as_ref().unwrap()[&2].diagnostics.network,
            Some("direct")
        );
        assert!(
            state.multiple.as_ref().unwrap()[&2]
                .diagnostics
                .close_reason
                .is_none()
        );
        unsafe {
            closed(&EOS_P2P_OnRemoteConnectionClosedInfo {
                ClientData: context,
                LocalUserId: local,
                RemoteUserId: first,
                SocketId: &socket,
                Reason: EOS_EConnectionClosedReason_EOS_CCR_ClosedByPeer,
            });
        }
        let peers = state.multiple.as_ref().unwrap();
        assert!(peers[&2].diagnostics.close_reason.is_some());
        assert_eq!(peers[&3].diagnostics.network, Some("direct"));
        assert!(peers[&3].diagnostics.close_reason.is_none());
        assert!(
            state.diagnostics.close_reason.is_none(),
            "one member cannot fail the platform"
        );
        // Once removed, delayed callbacks cannot resurrect its connection.
        state.multiple.as_mut().unwrap().remove(&2);
        unsafe {
            requested(&EOS_P2P_OnIncomingConnectionRequestInfo {
                ClientData: context,
                LocalUserId: local,
                RemoteUserId: first,
                SocketId: &socket,
            });
        }
        assert_eq!(state.multiple.as_ref().unwrap().len(), 1);
    }
    #[test]
    fn receive_overflow_records_only_local_queue_metadata() {
        let local = ptr::without_provenance_mut(1);
        let mut state = Callbacks {
            local_user: local,
            ..Default::default()
        };
        let mut info = EOS_P2P_OnIncomingPacketQueueFullInfo {
            ClientData: (&mut state as *mut Callbacks).cast(),
            PacketQueueMaxSizeBytes: 256 * 1024,
            PacketQueueCurrentSizeBytes: 256 * 1024 - 100,
            OverflowPacketLocalUserId: ptr::without_provenance_mut(2),
            OverflowPacketChannel: 0,
            OverflowPacketSizeBytes: 1200,
        };
        unsafe { incoming_queue_full(&info) };
        assert_eq!(state.diagnostics.incoming_queue_full_events, 0);
        info.OverflowPacketLocalUserId = local;
        unsafe {
            incoming_queue_full(&info);
            incoming_queue_full(&info);
        }
        assert_eq!(state.diagnostics.incoming_queue_full_events, 2);
        assert_eq!(
            state.diagnostics.incoming_queue_limit_bytes,
            Some(256 * 1024)
        );
        assert_eq!(state.diagnostics.incoming_queue_overflow_bytes, Some(1200));
        assert_eq!(state.diagnostics.send_backpressure, 0);
    }
    #[test]
    fn host_selects_only_first_peer_on_its_invitation_socket() {
        let local = ptr::without_provenance_mut(1);
        let first = ptr::without_provenance_mut(2);
        let other = ptr::without_provenance_mut(3);
        let socket = socket_id();
        let mut wrong = socket_id();
        wrong.SocketName[0] = b'X' as c_char;
        let mut state = Callbacks {
            local_user: local,
            socket: Some(socket),
            allow_incoming: true,
            ..Default::default()
        };
        let data = (&mut state as *mut Callbacks).cast();
        let mut request = EOS_P2P_OnIncomingConnectionRequestInfo {
            ClientData: data,
            LocalUserId: local,
            RemoteUserId: first,
            SocketId: &wrong,
        };
        unsafe {
            requested(&request);
        }
        assert!(state.expected_peer.is_null());
        assert!(!state.accept_pending);
        request.SocketId = &socket;
        unsafe {
            requested(&request);
        }
        assert_eq!(state.expected_peer, first);
        assert!(std::mem::take(&mut state.accept_pending));
        request.RemoteUserId = other;
        unsafe {
            requested(&request);
        }
        assert_eq!(state.expected_peer, first);
        assert!(!state.accept_pending);
        let mut expiration = EOS_Connect_AuthExpirationCallbackInfo {
            ClientData: data,
            LocalUserId: other,
        };
        unsafe {
            auth_expiring(&expiration);
        }
        assert!(!state.refresh_login);
        expiration.LocalUserId = local;
        unsafe {
            auth_expiring(&expiration);
        }
        assert!(state.refresh_login);
    }

    #[test]
    fn requests_require_selected_peer_local_user_and_socket() {
        // Opaque IDs are compared only, never dereferenced by these callbacks.
        let local = ptr::without_provenance_mut(1);
        let peer = ptr::without_provenance_mut(2);
        let stranger = ptr::without_provenance_mut(3);
        let mut state = Callbacks {
            local_user: local,
            ..Default::default()
        };
        let mut socket = socket_id();
        // Real callbacks may leave nonzero bytes beyond the string terminator.
        socket.SocketName[SOCKET_NAME.len() + 1..].fill(42);
        let mut other_socket = socket_id();
        other_socket.SocketName[0] = b'X' as c_char;
        let mut info = EOS_P2P_OnIncomingConnectionRequestInfo {
            ClientData: (&mut state as *mut Callbacks).cast(),
            LocalUserId: local,
            RemoteUserId: peer,
            SocketId: &socket,
        };
        unsafe { requested(&info) };
        assert!(!state.accept_pending, "no peer selected yet");
        state.expected_peer = peer;
        for (user, remote, socket) in [
            (stranger, peer, &socket as *const _),
            (local, stranger, &socket as *const _),
            (local, peer, &other_socket as *const _),
            (local, peer, ptr::null()),
        ] {
            info.LocalUserId = user;
            info.RemoteUserId = remote;
            info.SocketId = socket;
            unsafe { requested(&info) };
            assert!(!state.accept_pending);
        }
        assert_eq!(state.diagnostics.requests, 0);
        assert_eq!(state.diagnostics.ignored_events, 5);
        info.LocalUserId = local;
        info.RemoteUserId = peer;
        info.SocketId = &socket;
        unsafe {
            requested(&info);
            requested(&info);
        }
        assert!(state.accept_pending);
        assert_eq!(state.diagnostics.requests, 2);
    }

    #[test]
    fn connection_events_clear_stale_paths_and_retain_failure_reason() {
        let local = ptr::without_provenance_mut(1);
        let peer = ptr::without_provenance_mut(2);
        let mut state = Callbacks {
            local_user: local,
            expected_peer: peer,
            ..Default::default()
        };
        let socket = socket_id();
        let data = (&mut state as *mut Callbacks).cast();
        let established = EOS_P2P_OnPeerConnectionEstablishedInfo {
            ClientData: data,
            LocalUserId: local,
            RemoteUserId: peer,
            SocketId: &socket,
            NetworkType: EOS_ENetworkConnectionType_EOS_NCT_RelayedConnection,
            ..Default::default()
        };
        unsafe { connected(&established) };
        assert_eq!(
            state.network,
            Some(EOS_ENetworkConnectionType_EOS_NCT_RelayedConnection)
        );
        let interruption = EOS_P2P_OnPeerConnectionInterruptedInfo {
            ClientData: data,
            LocalUserId: local,
            RemoteUserId: peer,
            SocketId: &socket,
        };
        unsafe { interrupted(&interruption) };
        assert_eq!(state.network, None);
        assert_eq!(state.diagnostics.phase, "interrupted");
        unsafe { connected(&established) };
        let mut closure = EOS_P2P_OnRemoteConnectionClosedInfo {
            ClientData: data,
            LocalUserId: local,
            RemoteUserId: ptr::without_provenance_mut(3),
            SocketId: &socket,
            Reason: EOS_EConnectionClosedReason_EOS_CCR_ConnectionIgnored,
        };
        unsafe { closed(&closure) };
        assert!(
            state.network.is_some(),
            "other peers must not close this connection"
        );
        closure.RemoteUserId = peer;
        unsafe { closed(&closure) };
        assert_eq!(state.network, None);
        let json = serde_json::to_value(&state.diagnostics).unwrap();
        assert_eq!(json["phase"], "closed");
        assert_eq!(json["close_reason"], "ConnectionIgnored");
        assert_eq!(json["close_reason_code"], 11);
        assert_eq!(json["last_network"], "relay");
        assert_eq!(json["established"], 2);
        assert_eq!(json["interruptions"], 1);
        closure.Reason = 12345;
        unsafe { closed(&closure) };
        assert_eq!(state.diagnostics.close_reason, Some("Unrecognized"));
        assert_eq!(state.diagnostics.close_reason_code, Some(12345));
    }
}
#[test]
fn batched_request_and_close_retain_pending_acceptance_without_claiming_a_call() {
    let local = ptr::without_provenance_mut(1);
    let peer = ptr::without_provenance_mut(2);
    let socket = socket_id();
    let mut state = Callbacks {
        local_user: local,
        allow_incoming: true,
        socket: Some(socket),
        ..Default::default()
    };
    let data = (&mut state as *mut Callbacks).cast();
    state.timeline.tick_start();
    unsafe {
        requested(&EOS_P2P_OnIncomingConnectionRequestInfo {
            ClientData: data,
            LocalUserId: local,
            RemoteUserId: peer,
            SocketId: &socket,
        });
        closed(&EOS_P2P_OnRemoteConnectionClosedInfo {
            ClientData: data,
            LocalUserId: local,
            RemoteUserId: peer,
            SocketId: &socket,
            Reason: EOS_EConnectionClosedReason_EOS_CCR_TimedOut,
        });
    }
    state.timeline.tick_end();
    let timing = state.timeline.snapshot();
    assert_eq!(timing.accept_attempts, 0);
    assert_eq!(timing.accept_returns, 0);
    assert!(state.accept_pending);
    assert_eq!(
        timing
            .events
            .iter()
            .map(|event| event.kind)
            .collect::<Vec<_>>(),
        ["request_callback", "accept_queued", "closed_callback"]
    );
    assert!(timing.events.iter().all(|event| event.tick == 1));
    assert_eq!(timing.events[2].detail["accept_pending"], true);
    assert_eq!(timing.events[2].detail["reason_code"], 3);
    let encoded = serde_json::to_string(&timing).unwrap();
    assert!(
        !encoded.contains("ReverseRallyProbe1"),
        "socket capabilities must never enter diagnostics"
    );
    assert!(timing.events[0].elapsed_us <= timing.events[2].elapsed_us);
}
