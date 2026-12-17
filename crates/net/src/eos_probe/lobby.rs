//! Private join-by-ID lobbies. SDK identities, never packet fields, select peers.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};
#[path = "lobby_metadata.rs"]
mod metadata;

// P2P requests can arrive before the lobby membership notification. Retain only
// bounded, short-lived hints; these never authorize a peer by themselves.
#[derive(Default)]
pub(super) struct Requests(BTreeMap<usize, Instant>);
impl Requests {
    fn expire(&mut self, now: Instant) {
        self.0
            .retain(|_, at| now.duration_since(*at) < Duration::from_secs(60));
    }
    pub fn remember(&mut self, id: usize, now: Instant) {
        self.expire(now);
        if self.0.len() < 64 {
            self.0.entry(id).or_insert(now);
        }
    }
}

fn register_members(state: &mut Callbacks, allowed: &BTreeSet<usize>, guest: bool, now: Instant) {
    state.lobby_requests.expire(now);
    for &id in allowed {
        let peer = state
            .multiple
            .as_mut()
            .unwrap()
            .entry(id)
            .or_insert_with(|| Peer {
                // AcceptConnection also initiates a connection. Only guests initiate;
                // the host waits for an actual request from an authenticated member.
                accept: guest,
                ..Default::default()
            });
        if state.lobby_requests.0.remove(&id).is_some() {
            peer.accept = true;
            peer.diagnostics.requests += 1;
        }
    }
}

fn reset_rejoined_peer(state: &mut Callbacks, id: usize, now: Instant) {
    if let Some(peer) = state.multiple.as_mut().unwrap().remove(&id)
        && peer.accept
    {
        // A new request can match the old member entry earlier in this same SDK
        // tick. Carry that request across the reset instead of waiting forever
        // for another notification from an already accepted sender.
        state.lobby_requests.remember(id, now);
    }
}

#[derive(Clone, Default, Serialize)]
pub struct Diagnostics {
    pub joined: bool,
    pub members: u32,
    pub host_migration: bool,
    pub cleanup_requested: bool,
    pub cleanup_result: Option<EOS_EResult>,
}

#[derive(Default)]
pub(super) struct Peer {
    pub accept: bool,
    pub diagnostics: super::Diagnostics,
}
#[derive(Default)]
struct Events {
    lobby: Option<CString>,
    result: Option<(EOS_EResult, Option<CString>)>,
    cleanup: Option<EOS_EResult>,
    departed: BTreeSet<usize>,
    rejoined: BTreeSet<usize>,
}
unsafe extern "C" fn created(info: *const EOS_Lobby_CreateLobbyCallbackInfo) {
    unsafe {
        let i = &*info;
        let id = (!i.LobbyId.is_null()).then(|| CStr::from_ptr(i.LobbyId).to_owned());
        (*(i.ClientData as *mut Events)).lobby = id.clone();
        (*(i.ClientData as *mut Events)).result = Some((i.ResultCode, id));
    }
}
unsafe extern "C" fn joined(info: *const EOS_Lobby_JoinLobbyByIdCallbackInfo) {
    unsafe {
        let i = &*info;
        let id = (!i.LobbyId.is_null()).then(|| CStr::from_ptr(i.LobbyId).to_owned());
        (*(i.ClientData as *mut Events)).lobby = id.clone();
        (*(i.ClientData as *mut Events)).result = Some((i.ResultCode, id));
    }
}
unsafe extern "C" fn destroyed(info: *const EOS_Lobby_DestroyLobbyCallbackInfo) {
    unsafe {
        let i = &*info;
        (*(i.ClientData as *mut Events)).cleanup = Some(i.ResultCode);
    }
}
unsafe extern "C" fn left(info: *const EOS_Lobby_LeaveLobbyCallbackInfo) {
    unsafe {
        let i = &*info;
        (*(i.ClientData as *mut Events)).cleanup = Some(i.ResultCode);
    }
}
unsafe extern "C" fn member(info: *const EOS_Lobby_LobbyMemberStatusReceivedCallbackInfo) {
    unsafe {
        let i = &*info;
        let events = &mut *(i.ClientData as *mut Events);
        if !i.LobbyId.is_null() && events.lobby.as_deref() == Some(CStr::from_ptr(i.LobbyId)) {
            let id = i.TargetUserId as usize;
            if i.CurrentStatus == EOS_ELobbyMemberStatus_EOS_LMS_JOINED {
                if events.departed.remove(&id) {
                    events.rejoined.insert(id);
                }
            } else {
                events.rejoined.remove(&id);
                events.departed.insert(id);
            }
        }
    }
}

pub struct Lobby {
    pub client: SessionClient,
    handle: EOS_HLobby,
    events: Box<Events>,
    notification: EOS_NotificationId,
    invitation: Option<crate::eos::Invitation>,
    id: Option<CString>,
    owner: usize,
    capacity: u32,
    started: bool,
    ready: bool,
    closing: bool,
    cancelled: bool,
    retired: BTreeSet<usize>,
    rejoined: BTreeSet<usize>,
    member_count: u32,
    metadata: metadata::Metadata,
    public: bool,
    discovery: Option<crate::eos::discovery::Selection>,
    socket_name: String,
    discovery_ping: Option<super::discovery_ping::Transport>,
    ping_attempted: bool,
    receive_channel: u8,
}
impl Lobby {
    pub fn open(options: &crate::eos::Options, socket: &str, capacity: u32) -> Result<Self> {
        ensure!(
            (2..=crate::lan::MEMBER_LIMIT).contains(&(capacity as usize)),
            "Private lobby capacity is two to {} members",
            crate::lan::MEMBER_LIMIT
        );
        let mut client = SessionClient::open_socket(
            &options.library,
            options.read_config()?,
            &options.cache,
            false,
            socket,
            false,
        )?;
        client.state.multiple = Some(BTreeMap::new());
        let handle = unsafe { (client.api.EOS_Platform_GetLobbyInterface)(client.platform) };
        ensure!(!handle.is_null(), "EOS Lobby interface unavailable");
        let mut lobby = Self {
            client,
            handle,
            events: Box::default(),
            notification: 0,
            invitation: options.invitation.clone(),
            id: None,
            owner: 0,
            capacity,
            started: false,
            ready: false,
            closing: false,
            cancelled: false,
            retired: BTreeSet::new(),
            rejoined: BTreeSet::new(),
            member_count: 0,
            metadata: Default::default(),
            public: options.public_lobby,
            discovery: options.discovery.clone(),
            socket_name: socket.to_owned(),
            discovery_ping: None,
            ping_attempted: false,
            receive_channel: 0,
        };
        let data = (&mut *lobby.events as *mut Events).cast();
        lobby.notification = unsafe {
            (lobby
                .client
                .api
                .EOS_Lobby_AddNotifyLobbyMemberStatusReceived)(
                handle,
                &EOS_Lobby_AddNotifyLobbyMemberStatusReceivedOptions {
                    ApiVersion: EOS_LOBBY_ADDNOTIFYLOBBYMEMBERSTATUSRECEIVED_API_LATEST as i32,
                },
                data,
                Some(member),
            )
        };
        ensure!(
            lobby.notification != 0,
            "Register lobby membership notification"
        );
        lobby.subscribe_metadata()?;
        Ok(lobby)
    }
    pub fn tick(&mut self) -> Result<()> {
        let tick = self.client.tick();
        // A successful create/join may arrive in the same tick as a platform
        // error. Retain its ID first so cancellation can still leave/destroy it.
        if let Some((result, id)) = self.events.result.take() {
            self.client.check(
                result,
                "EOS private lobby create/join (check Lobby client-policy permissions)",
            )?;
            self.id = Some(id.context("EOS returned no lobby ID")?);
            self.ready = true;
        }
        tick?;
        self.tick_discovery_ping();
        if !self.started && !self.client.local.is_null() && !self.cancelled {
            self.started = true;
            let data = (&mut *self.events as *mut Events).cast();
            if let Some(invite) = &self.invitation {
                self.owner = self.parse_user(&invite.host)? as usize;
                ensure!(
                    self.owner != self.client.local as usize,
                    "Lobby host and guest have the same EOS identity; separate cache directories do not create separate users. Use distinct OS accounts/devices or configured external Connect identities"
                );
                self.id = Some(CString::new(
                    invite.lobby.as_deref().context("Missing lobby ID")?,
                )?);
                unsafe {
                    (self.client.api.EOS_Lobby_JoinLobbyById)(
                        self.handle,
                        &EOS_Lobby_JoinLobbyByIdOptions {
                            ApiVersion: EOS_LOBBY_JOINLOBBYBYID_API_LATEST as i32,
                            LocalUserId: self.client.local,
                            LobbyId: self.id.as_ref().unwrap().as_ptr(),
                            ..Default::default()
                        },
                        data,
                        Some(joined),
                    );
                }
            } else {
                self.owner = self.client.local as usize;
                unsafe {
                    (self.client.api.EOS_Lobby_CreateLobby)(
                        self.handle,
                        &EOS_Lobby_CreateLobbyOptions {
                            ApiVersion: EOS_LOBBY_CREATELOBBY_API_LATEST as i32,
                            LocalUserId: self.client.local,
                            MaxLobbyMembers: self.capacity,
                            PermissionLevel: if self.public {
                                EOS_ELobbyPermissionLevel_EOS_LPL_PUBLICADVERTISED
                            } else {
                                EOS_ELobbyPermissionLevel_EOS_LPL_INVITEONLY
                            },
                            BucketId: if self.public {
                                c"ReverseRallyPublic1".as_ptr()
                            } else {
                                c"ReverseRallyPrivate1".as_ptr()
                            },
                            bDisableHostMigration: 1,
                            bEnableJoinById: 1,
                            bRejoinAfterKickRequiresInvite: 1,
                            ..Default::default()
                        },
                        data,
                        Some(created),
                    );
                }
            }
        }
        if !self.ready || self.closing {
            return Ok(());
        }
        ensure!(
            !self.events.departed.contains(&(self.client.local as usize))
                && !self.events.departed.contains(&self.owner),
            "Private lobby closed or host departed; host migration is disabled"
        );
        let members = self.members()?;
        self.retired.retain(|id| members.contains(id));
        self.events.departed.retain(|id| members.contains(id));
        for id in std::mem::take(&mut self.events.rejoined) {
            // The new guest may already have sent its P2P request during this
            // Tick. Retire only our old bookkeeping; closing by PUID here would
            // close that fresh route too and discard its pending request.
            reset_rejoined_peer(&mut self.client.state, id, Instant::now());
            self.retired.remove(&id);
            self.rejoined.insert(id);
        }
        self.member_count = members.len() as u32;
        let allowed: BTreeSet<_> = members
            .into_iter()
            .filter(|id| {
                *id != self.client.local as usize
                    && (self.invitation.is_none() || *id == self.owner)
                    && !self.retired.contains(id)
                    && !self.events.departed.contains(id)
            })
            .collect();
        let removed: Vec<_> = self
            .peers()
            .keys()
            .filter(|id| !allowed.contains(id))
            .copied()
            .collect();
        for id in removed {
            self.close_peer(id)?;
        }
        register_members(
            &mut self.client.state,
            &allowed,
            self.invitation.is_some(),
            Instant::now(),
        );
        let pending: Vec<_> = self
            .peers()
            .iter()
            .filter_map(|(id, p)| p.accept.then_some(*id))
            .collect();
        for id in pending {
            self.client.state.timeline.accept_attempt();
            let result = unsafe {
                (self.client.api.EOS_P2P_AcceptConnection)(
                    self.client.p2p,
                    &EOS_P2P_AcceptConnectionOptions {
                        ApiVersion: EOS_P2P_ACCEPTCONNECTION_API_LATEST as i32,
                        LocalUserId: self.client.local,
                        RemoteUserId: id as EOS_ProductUserId,
                        SocketId: &self.client.socket,
                    },
                )
            };
            self.client.state.timeline.accept_return(result);
            self.client
                .check(result, "Accept authenticated lobby member")?;
            self.client
                .state
                .multiple
                .as_mut()
                .unwrap()
                .get_mut(&id)
                .unwrap()
                .accept = false;
        }
        Ok(())
    }
    fn tick_discovery_ping(&mut self) {
        if self.public
            && self.invitation.is_none()
            && !self.client.local.is_null()
            && !self.cancelled
        {
            if !self.ping_attempted {
                self.ping_attempted = true;
                self.discovery_ping = super::discovery_ping::Transport::host(
                    &self.client,
                    &super::discovery_ping::socket_name(&self.socket_name),
                )
                .ok();
            }
            if let Some(ping) = &mut self.discovery_ping {
                ping.tick(&self.client);
            }
        }
    }
    fn parse_user(&self, text: &str) -> Result<EOS_ProductUserId> {
        let text = CString::new(text)?;
        let user = unsafe { (self.client.api.EOS_ProductUserId_FromString)(text.as_ptr()) };
        ensure!(
            !user.is_null() && unsafe { (self.client.api.EOS_ProductUserId_IsValid)(user) } != 0,
            "Invalid lobby owner identity"
        );
        Ok(user)
    }
    fn members(&self) -> Result<BTreeSet<usize>> {
        let mut details = ptr::null_mut();
        self.client.check(
            unsafe {
                (self.client.api.EOS_Lobby_CopyLobbyDetailsHandle)(
                    self.handle,
                    &EOS_Lobby_CopyLobbyDetailsHandleOptions {
                        ApiVersion: EOS_LOBBY_COPYLOBBYDETAILSHANDLE_API_LATEST as i32,
                        LobbyId: self.id.as_ref().unwrap().as_ptr(),
                        LocalUserId: self.client.local,
                    },
                    &mut details,
                )
            },
            "Read private lobby membership",
        )?;
        // All reads below are synchronous; release the copied handle before validation.
        let owner = unsafe {
            (self.client.api.EOS_LobbyDetails_GetLobbyOwner)(
                details,
                &EOS_LobbyDetails_GetLobbyOwnerOptions {
                    ApiVersion: EOS_LOBBYDETAILS_GETLOBBYOWNER_API_LATEST as i32,
                },
            )
        };
        let count = unsafe {
            (self.client.api.EOS_LobbyDetails_GetMemberCount)(
                details,
                &EOS_LobbyDetails_GetMemberCountOptions {
                    ApiVersion: EOS_LOBBYDETAILS_GETMEMBERCOUNT_API_LATEST as i32,
                },
            )
        };
        let members: BTreeSet<_> = (0..count.min(5))
            .map(|index| unsafe {
                (self.client.api.EOS_LobbyDetails_GetMemberByIndex)(
                    details,
                    &EOS_LobbyDetails_GetMemberByIndexOptions {
                        ApiVersion: EOS_LOBBYDETAILS_GETMEMBERBYINDEX_API_LATEST as i32,
                        MemberIndex: index,
                    },
                ) as usize
            })
            .collect();
        unsafe {
            (self.client.api.EOS_LobbyDetails_Release)(details);
        }
        validate_members(
            owner as usize,
            self.owner,
            self.client.local as usize,
            count,
            &members,
        )?;
        Ok(members)
    }
    pub fn id(&self) -> Option<&str> {
        self.ready
            .then(|| self.id.as_ref()?.to_str().ok())
            .flatten()
    }
    pub fn peer_ids(&self) -> Vec<usize> {
        self.peers().keys().copied().collect()
    }
    fn peers(&self) -> &BTreeMap<usize, Peer> {
        self.client.state.multiple.as_ref().unwrap()
    }
    pub fn diagnostics(&self, peer: usize) -> Option<super::Diagnostics> {
        self.peers().get(&peer).map(|p| p.diagnostics.clone())
    }
    pub fn summary(&self) -> super::Diagnostics {
        let mut diagnostics = self.client.diagnostics();
        diagnostics.lobby = Some(Diagnostics {
            joined: self.ready,
            members: self.member_count,
            host_migration: false,
            cleanup_requested: self.closing,
            cleanup_result: self.events.cleanup,
        });
        diagnostics
    }
    pub fn close_peer(&mut self, peer: usize) -> Result<()> {
        self.retired.insert(peer);
        self.client.state.lobby_requests.0.remove(&peer);
        self.client.state.multiple.as_mut().unwrap().remove(&peer);
        self.client.check(
            unsafe {
                (self.client.api.EOS_P2P_CloseConnection)(
                    self.client.p2p,
                    &EOS_P2P_CloseConnectionOptions {
                        ApiVersion: EOS_P2P_CLOSECONNECTION_API_LATEST as i32,
                        LocalUserId: self.client.local,
                        RemoteUserId: peer as EOS_ProductUserId,
                        SocketId: &self.client.socket,
                    },
                )
            },
            "Close lobby peer",
        )
    }
    pub fn send(&mut self, peer: usize, bytes: &[u8]) -> Result<bool> {
        self.send_channel(peer, 0, bytes)
    }
    pub fn send_channel(&mut self, peer: usize, channel: u8, bytes: &[u8]) -> Result<bool> {
        ensure!(
            self.peers().contains_key(&peer),
            "EOS sender is not a lobby member"
        );
        self.client.peer = peer as EOS_ProductUserId;
        let sent = self.client.send(channel, bytes)?;
        let diagnostics = &mut self
            .client
            .state
            .multiple
            .as_mut()
            .unwrap()
            .get_mut(&peer)
            .unwrap()
            .diagnostics;
        if sent {
            diagnostics.packets_queued += 1;
        } else {
            diagnostics.send_backpressure += 1;
        }
        Ok(sent)
    }
    pub fn receive(&mut self) -> Result<Option<(usize, u8, Vec<u8>)>> {
        for _ in 0..2 {
            let channel = self.receive_channel;
            self.receive_channel ^= 1;
            if let Some(packet) = self.receive_channel(channel)? {
                return Ok(Some(packet));
            }
        }
        Ok(None)
    }
    fn receive_channel(&mut self, requested: u8) -> Result<Option<(usize, u8, Vec<u8>)>> {
        let mut bytes = [0; EOS_P2P_MAX_PACKET_SIZE as usize];
        let (mut peer, mut socket, mut channel, mut length) = (
            ptr::null_mut(),
            EOS_P2P_SocketId {
                ApiVersion: EOS_P2P_SOCKETID_API_LATEST as i32,
                ..Default::default()
            },
            0,
            0,
        );
        let result = unsafe {
            (self.client.api.EOS_P2P_ReceivePacket)(
                self.client.p2p,
                &EOS_P2P_ReceivePacketOptions {
                    ApiVersion: EOS_P2P_RECEIVEPACKET_API_LATEST as i32,
                    LocalUserId: self.client.local,
                    MaxDataSizeBytes: bytes.len() as u32,
                    RequestedChannel: &requested,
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
        self.client.check(result, "Receive lobby packet")?;
        ensure!(
            length as usize <= bytes.len(),
            "Invalid lobby packet length"
        );
        if !self.peers().contains_key(&(peer as usize))
            || !same_socket(&socket, &self.client.socket)
        {
            return Ok(Some((0, channel, Vec::new())));
        }
        self.client
            .state
            .multiple
            .as_mut()
            .unwrap()
            .get_mut(&(peer as usize))
            .unwrap()
            .diagnostics
            .packets_received += 1;
        self.client.state.diagnostics.packets_received += 1;
        Ok(Some((
            peer as usize,
            channel,
            bytes[..length as usize].to_vec(),
        )))
    }
    pub fn begin_close(&mut self) {
        self.cancelled = true;
        if let Some(mut ping) = self.discovery_ping.take() {
            ping.close(&self.client);
        }
        if self.closing || !self.ready {
            return;
        }
        self.closing = true;
        let data = (&mut *self.events as *mut Events).cast();
        let id = self.id.as_ref().unwrap().as_ptr();
        unsafe {
            if self.invitation.is_none() {
                (self.client.api.EOS_Lobby_DestroyLobby)(
                    self.handle,
                    &EOS_Lobby_DestroyLobbyOptions {
                        ApiVersion: EOS_LOBBY_DESTROYLOBBY_API_LATEST as i32,
                        LocalUserId: self.client.local,
                        LobbyId: id,
                    },
                    data,
                    Some(destroyed),
                );
            } else {
                (self.client.api.EOS_Lobby_LeaveLobby)(
                    self.handle,
                    &EOS_Lobby_LeaveLobbyOptions {
                        ApiVersion: EOS_LOBBY_LEAVELOBBY_API_LATEST as i32,
                        LocalUserId: self.client.local,
                        LobbyId: id,
                    },
                    data,
                    Some(left),
                );
            }
        }
    }
    pub fn closed(&self) -> bool {
        self.events.cleanup.is_some() || (!self.started && !self.ready)
    }
    pub fn take_rejoined(&mut self) -> BTreeSet<usize> {
        std::mem::take(&mut self.rejoined)
    }
    /// A new member-owned connection nonce can recover a failed P2P route even
    /// when EOS kept the authenticated user in the lobby throughout the outage.
    pub fn recover_retired(&mut self, id: usize) -> bool {
        if self.events.departed.contains(&id) {
            return false;
        }
        self.retired.remove(&id)
    }
    pub fn peer_departed(&self) -> bool {
        self.invitation.is_some()
            && (self.events.departed.contains(&self.owner)
                || self.peers().get(&self.owner).is_some_and(|p| {
                    p.diagnostics.close_reason_code
                        == Some(EOS_EConnectionClosedReason_EOS_CCR_ClosedByPeer)
                }))
    }
}
fn validate_members(
    owner: usize,
    expected: usize,
    local: usize,
    count: u32,
    members: &BTreeSet<usize>,
) -> Result<()> {
    ensure!(
        owner != 0 && owner == expected && members.contains(&owner),
        "Private lobby owner differs from invitation or departed"
    );
    ensure!(
        count as usize <= crate::lan::MEMBER_LIMIT
            && members.len() == count as usize
            && !members.contains(&0)
            && members.contains(&local),
        "Invalid or duplicate lobby membership"
    );
    Ok(())
}
impl Drop for Lobby {
    fn drop(&mut self) {
        if let Some(ping) = &mut self.discovery_ping {
            ping.close(&self.client);
        }
        self.unsubscribe_metadata();
        // Keep callback storage alive until the platform releases outstanding calls.
        if self.notification != 0 {
            unsafe {
                (self
                    .client
                    .api
                    .EOS_Lobby_RemoveNotifyLobbyMemberStatusReceived)(
                    self.handle,
                    self.notification,
                );
            }
        }
        self.client.reusable = (self.events.cleanup == Some(EOS_EResult_EOS_Success)
            || (!self.started && !self.ready))
            && self.metadata.callbacks_complete();
        // A timed-out leave/create/update still releases the platform before
        // Events/Metadata storage. A completed leave can reuse the login safely.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn callbacks() -> Callbacks {
        Callbacks {
            local_user: ptr::without_provenance_mut(1),
            multiple: Some(BTreeMap::new()),
            socket: Some(socket_id()),
            ..Default::default()
        }
    }
    fn request(state: &mut Callbacks, local: usize, remote: usize, socket: &EOS_P2P_SocketId) {
        unsafe {
            requested(&EOS_P2P_OnIncomingConnectionRequestInfo {
                ClientData: (state as *mut Callbacks).cast(),
                LocalUserId: ptr::without_provenance_mut(local),
                RemoteUserId: ptr::without_provenance_mut(remote),
                SocketId: socket,
            });
        }
    }
    #[test]
    fn lobby_guest_initiates_once_host_waits_for_validated_request_in_either_order() {
        let mut guest = callbacks();
        let now = Instant::now();
        register_members(&mut guest, &BTreeSet::from([2]), true, now);
        assert!(guest.multiple.as_ref().unwrap()[&2].accept);
        guest.multiple.as_mut().unwrap().get_mut(&2).unwrap().accept = false;
        register_members(&mut guest, &BTreeSet::from([2]), true, now);
        assert!(
            !guest.multiple.as_ref().unwrap()[&2].accept,
            "do not initiate every tick"
        );

        for request_first in [false, true] {
            let mut host = callbacks();
            let socket = socket_id();
            if request_first {
                request(&mut host, 1, 2, &socket);
                assert!(host.multiple.as_ref().unwrap().is_empty());
                register_members(&mut host, &BTreeSet::new(), false, Instant::now());
                assert!(
                    host.multiple.as_ref().unwrap().is_empty(),
                    "request is not membership"
                );
            }
            register_members(&mut host, &BTreeSet::from([2, 3]), false, Instant::now());
            if !request_first {
                assert!(!host.multiple.as_ref().unwrap()[&2].accept);
                request(&mut host, 1, 2, &socket);
            }
            let peers = host.multiple.as_ref().unwrap();
            assert!(peers[&2].accept);
            assert_eq!(peers[&2].diagnostics.requests, 1);
            assert!(
                !peers[&3].accept,
                "other members must also initiate themselves"
            );
        }
    }
    #[test]
    fn rejoin_keeps_requests_received_before_or_after_membership_reset() {
        for request_first in [false, true] {
            let mut host = callbacks();
            let now = Instant::now();
            register_members(&mut host, &BTreeSet::from([2, 3]), false, now);
            host.multiple
                .as_mut()
                .unwrap()
                .get_mut(&2)
                .unwrap()
                .diagnostics
                .close_reason = Some("ClosedByPeer");
            if request_first {
                request(&mut host, 1, 2, &socket_id());
            }
            reset_rejoined_peer(&mut host, 2, now);
            if !request_first {
                request(&mut host, 1, 2, &socket_id());
            }
            register_members(&mut host, &BTreeSet::from([2, 3]), false, now);
            let peers = host.multiple.as_ref().unwrap();
            assert!(peers[&2].accept);
            assert!(peers[&2].diagnostics.close_reason.is_none());
            assert!(!peers[&3].accept);
        }
    }
    #[test]
    fn lobby_pending_requests_require_matching_identity_socket_and_current_membership() {
        let mut host = callbacks();
        let socket = socket_id();
        let mut other_socket = socket_id();
        other_socket.SocketName[0] = b'X' as c_char;
        request(&mut host, 9, 2, &socket);
        request(&mut host, 1, 2, &other_socket);
        request(&mut host, 1, 0, &socket);
        request(&mut host, 1, 1, &socket);
        assert!(host.lobby_requests.0.is_empty());
        request(&mut host, 1, 4, &socket);
        register_members(&mut host, &BTreeSet::from([2, 3]), false, Instant::now());
        assert!(host.multiple.as_ref().unwrap().values().all(|p| !p.accept));
        assert!(!host.multiple.as_ref().unwrap().contains_key(&4));
        // A departed/retired identity is excluded from the caller's allowed set.
        host.multiple.as_mut().unwrap().remove(&2);
        request(&mut host, 1, 2, &socket);
        register_members(&mut host, &BTreeSet::from([3]), false, Instant::now());
        assert!(!host.multiple.as_ref().unwrap().contains_key(&2));
    }
    #[test]
    fn lobby_pending_requests_expire_and_have_a_fixed_bound() {
        let mut host = callbacks();
        let now = Instant::now();
        for id in 2..102 {
            host.lobby_requests.remember(id, now);
        }
        assert_eq!(host.lobby_requests.0.len(), 64);
        let later = now + Duration::from_secs(60);
        register_members(&mut host, &BTreeSet::from([2]), false, later);
        assert!(host.lobby_requests.0.is_empty());
        assert!(!host.multiple.as_ref().unwrap()[&2].accept);
        host.lobby_requests.remember(2, later);
        register_members(&mut host, &BTreeSet::from([2]), false, later);
        assert!(host.multiple.as_ref().unwrap()[&2].accept);
    }
    #[test]
    fn lobby_membership_rejects_owner_change_missing_local_and_duplicate_users() {
        let members = BTreeSet::from([1, 2, 3, 4]);
        assert!(validate_members(1, 1, 2, 4, &members).is_ok());
        assert!(validate_members(2, 1, 2, 4, &members).is_err());
        assert!(validate_members(1, 1, 5, 4, &members).is_err());
        assert!(validate_members(1, 1, 2, 4, &BTreeSet::from([1, 2, 3])).is_err());
        assert!(validate_members(1, 1, 2, 5, &BTreeSet::from([1, 2, 3, 4, 5])).is_err());
        assert!(validate_members(1, 1, 2, 3, &BTreeSet::from([1, 2, 0])).is_err());
    }
    #[test]
    fn lobby_membership_events_are_scoped_and_authenticated_rejoins_clear_departure() {
        let mut events = Events {
            lobby: Some(c"private-lobby".to_owned()),
            ..Default::default()
        };
        let data = (&mut events as *mut Events).cast();
        let mut info = EOS_Lobby_LobbyMemberStatusReceivedCallbackInfo {
            ClientData: data,
            LobbyId: c"unrelated".as_ptr(),
            TargetUserId: ptr::without_provenance_mut(2),
            CurrentStatus: EOS_ELobbyMemberStatus_EOS_LMS_LEFT,
        };
        unsafe {
            member(&info);
        }
        assert!(events.departed.is_empty());
        info.LobbyId = c"private-lobby".as_ptr();
        unsafe {
            member(&info);
        }
        info.CurrentStatus = EOS_ELobbyMemberStatus_EOS_LMS_JOINED;
        unsafe {
            member(&info);
        }
        assert!(events.departed.is_empty());
        assert_eq!(events.rejoined, BTreeSet::from([2]));
        events.rejoined.clear();
        unsafe {
            member(&info);
        }
        assert!(
            events.rejoined.is_empty(),
            "Duplicate join must not replace a healthy connection"
        );
    }
}
