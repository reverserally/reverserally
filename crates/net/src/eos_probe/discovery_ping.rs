//! Bounded discovery-only sockets. These peers never enter the race peer map.
use super::*;
use crate::eos::{
    discovery::Selection,
    discovery_ping::{CHANNEL, Probe, Status, TIMEOUT, decode, packet},
};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

// The race socket is random hex. A distinct prefix keeps discovery traffic and
// connection lifetime separate while retaining 124 bits of unpredictable naming.
pub(super) fn socket_name(race: &str) -> String {
    format!("P{}", race.chars().take(31).collect::<String>())
}
fn socket(name: &str) -> EOS_P2P_SocketId {
    let mut id = EOS_P2P_SocketId {
        ApiVersion: EOS_P2P_SOCKETID_API_LATEST as i32,
        ..Default::default()
    };
    for (to, from) in id.SocketName.iter_mut().zip(name.bytes()) {
        *to = from as c_char;
    }
    id
}
struct Peer {
    id: EOS_ProductUserId,
    socket: EOS_P2P_SocketId,
    accept: bool,
    expires: Instant,
    replies: u8,
    last_hello: Option<Instant>,
    probe: Option<Probe>,
    row: Option<usize>,
}
struct State {
    local: EOS_ProductUserId,
    host: Option<EOS_P2P_SocketId>,
    peers: Vec<Peer>,
    admissions: VecDeque<Instant>,
}
impl State {
    fn request(
        &mut self,
        local: EOS_ProductUserId,
        remote: EOS_ProductUserId,
        socket: &EOS_P2P_SocketId,
        now: Instant,
    ) {
        if local != self.local || remote.is_null() || remote == local {
            return;
        }
        let existing = self
            .peers
            .iter()
            .position(|p| p.id == remote && same_socket(&p.socket, socket));
        if self.host.is_none() {
            if let Some(index) = existing {
                self.peers[index].accept = true;
            }
            return;
        }
        if !self.host.as_ref().is_some_and(|s| same_socket(s, socket))
            || existing.is_some_and(|i| self.peers[i].accept)
        {
            return;
        }
        self.admissions
            .retain(|at| now.duration_since(*at) < Duration::from_secs(1));
        if (existing.is_some() || self.peers.len() < 32) && self.admissions.len() < 8 {
            self.admissions.push_back(now);
            let peer = Peer {
                id: remote,
                socket: *socket,
                accept: true,
                expires: now + TIMEOUT,
                replies: 0,
                last_hello: None,
                probe: None,
                row: None,
            };
            // Refresh opens a new connection using the same EOS identity/socket.
            // Its reply budget and deadline must not belong to the previous search.
            if let Some(index) = existing {
                self.peers[index] = peer;
            } else {
                self.peers.push(peer);
            }
        }
    }
    fn closed(
        &mut self,
        local: EOS_ProductUserId,
        remote: EOS_ProductUserId,
        socket: &EOS_P2P_SocketId,
    ) {
        if local != self.local {
            return;
        }
        self.peers.retain_mut(|p| {
            if p.id != remote || !same_socket(&p.socket, socket) {
                return true;
            }
            if let Some(probe) = &mut p.probe {
                if probe.status == Status::Measuring {
                    probe.status = Status::Unavailable;
                }
                true
            } else {
                false
            }
        });
    }
}
unsafe extern "C" fn requested(info: *const EOS_P2P_OnIncomingConnectionRequestInfo) {
    unsafe {
        let i = &*info;
        if !i.SocketId.is_null() {
            let state = &mut *i.ClientData.cast::<State>();
            state.request(i.LocalUserId, i.RemoteUserId, &*i.SocketId, Instant::now());
        }
    }
}
unsafe extern "C" fn closed(info: *const EOS_P2P_OnRemoteConnectionClosedInfo) {
    unsafe {
        let i = &*info;
        // Locally expired host peers have already been removed. A delayed local
        // close notification must not retire a newer request for that socket.
        if !i.SocketId.is_null()
            && i.Reason != EOS_EConnectionClosedReason_EOS_CCR_ClosedByLocalUser
        {
            let state = &mut *i.ClientData.cast::<State>();
            state.closed(i.LocalUserId, i.RemoteUserId, &*i.SocketId);
        }
    }
}
pub(super) struct Transport {
    state: Box<State>,
    notification: EOS_NotificationId,
    closed_notification: EOS_NotificationId,
}
impl Transport {
    pub fn host(client: &Client, name: &str) -> Result<Self> {
        Self::open(client, Some(socket(name)), Vec::new())
    }
    pub fn browser(client: &Client, rows: &mut [Selection]) -> Result<Self> {
        let now = Instant::now();
        let mut peers = Vec::new();
        for (index, row) in rows.iter_mut().enumerate() {
            let Some(name) = &row.ping_socket else {
                continue;
            };
            let host = CString::new(row.invitation.host.as_str())?;
            let id = unsafe { (client.api.EOS_ProductUserId_FromString)(host.as_ptr()) };
            if id == client.local {
                row.ping = Status::ThisDevice;
            } else if !id.is_null() && unsafe { (client.api.EOS_ProductUserId_IsValid)(id) } != 0 {
                peers.push(Peer {
                    id,
                    socket: socket(name),
                    accept: true,
                    expires: now + TIMEOUT,
                    replies: 0,
                    last_hello: None,
                    probe: Some(Probe::new(now)?),
                    row: Some(index),
                });
                row.ping = Status::Measuring;
            }
        }
        Self::open(client, None, peers)
    }
    fn open(client: &Client, host: Option<EOS_P2P_SocketId>, peers: Vec<Peer>) -> Result<Self> {
        let mut transport = Self {
            state: Box::new(State {
                local: client.local,
                host,
                peers,
                admissions: VecDeque::new(),
            }),
            notification: 0,
            closed_notification: 0,
        };
        transport.notification = unsafe {
            (client.api.EOS_P2P_AddNotifyPeerConnectionRequest)(
                client.p2p,
                &EOS_P2P_AddNotifyPeerConnectionRequestOptions {
                    ApiVersion: EOS_P2P_ADDNOTIFYPEERCONNECTIONREQUEST_API_LATEST as i32,
                    LocalUserId: client.local,
                    SocketId: transport.state.host.as_ref().map_or(ptr::null(), |s| s),
                },
                (&mut *transport.state as *mut State).cast(),
                Some(requested),
            )
        };
        ensure!(
            transport.notification != 0,
            "Discovery ping listener unavailable"
        );
        transport.closed_notification = unsafe {
            (client.api.EOS_P2P_AddNotifyPeerConnectionClosed)(
                client.p2p,
                &EOS_P2P_AddNotifyPeerConnectionClosedOptions {
                    ApiVersion: EOS_P2P_ADDNOTIFYPEERCONNECTIONCLOSED_API_LATEST as i32,
                    LocalUserId: client.local,
                    SocketId: transport.state.host.as_ref().map_or(ptr::null(), |s| s),
                },
                (&mut *transport.state as *mut State).cast(),
                Some(closed),
            )
        };
        if transport.closed_notification == 0 {
            transport.close(client);
            anyhow::bail!("Discovery ping closure listener unavailable");
        }
        Ok(transport)
    }
    pub fn tick(&mut self, client: &Client) {
        let now = Instant::now();
        for peer in &mut self.state.peers {
            if peer.accept {
                peer.accept = false;
                let result = unsafe {
                    (client.api.EOS_P2P_AcceptConnection)(
                        client.p2p,
                        &EOS_P2P_AcceptConnectionOptions {
                            ApiVersion: EOS_P2P_ACCEPTCONNECTION_API_LATEST as i32,
                            LocalUserId: client.local,
                            RemoteUserId: peer.id,
                            SocketId: &peer.socket,
                        },
                    )
                };
                if result != EOS_EResult_EOS_Success
                    && let Some(probe) = &mut peer.probe
                {
                    probe.status = Status::Unavailable;
                }
            }
            if let Some(bytes) = peer.probe.as_mut().and_then(|p| p.tick(now)) {
                send(client, peer, &bytes);
            }
        }
        // Read only the discovery channel. Race/lobby readers poll their own channels.
        for _ in 0..64 {
            let mut bytes = [0; EOS_P2P_MAX_PACKET_SIZE as usize];
            let (mut remote, mut id, mut channel, mut length) = (ptr::null_mut(), socket(""), 0, 0);
            let result = unsafe {
                (client.api.EOS_P2P_ReceivePacket)(
                    client.p2p,
                    &EOS_P2P_ReceivePacketOptions {
                        ApiVersion: EOS_P2P_RECEIVEPACKET_API_LATEST as i32,
                        LocalUserId: client.local,
                        MaxDataSizeBytes: bytes.len() as u32,
                        RequestedChannel: &CHANNEL,
                    },
                    &mut remote,
                    &mut id,
                    &mut channel,
                    bytes.as_mut_ptr().cast(),
                    &mut length,
                )
            };
            if result != EOS_EResult_EOS_Success {
                break;
            }
            if length as usize > bytes.len() {
                continue;
            }
            let Some(peer) = self
                .state
                .peers
                .iter_mut()
                .find(|p| p.id == remote && same_socket(&p.socket, &id))
            else {
                continue;
            };
            let bytes = &bytes[..length as usize];
            let response = if let Some(probe) = &mut peer.probe {
                probe.receive(bytes, now)
            } else {
                reply(peer, bytes, now)
            };
            if let Some(response) = response {
                send(client, peer, &response);
            }
        }
        // Keep completed browser results until the caller copies them; host hints
        // expire independently of membership, even if a browser disappears.
        self.state.peers.retain(|peer| {
            if peer.probe.is_none() && now >= peer.expires {
                close_peer(client, peer);
                false
            } else {
                true
            }
        });
    }
    pub fn update(&self, rows: &mut [Selection]) {
        for peer in &self.state.peers {
            if let (Some(index), Some(probe)) = (peer.row, &peer.probe) {
                rows[index].ping = probe.status;
            }
        }
    }
    pub fn finished(&self) -> bool {
        self.state.peers.iter().all(|p| {
            p.probe
                .as_ref()
                .is_none_or(|p| p.status != Status::Measuring)
        })
    }
    // Owners call this before dropping Client and its platform, or cancelling.
    pub fn close(&mut self, client: &Client) {
        if self.closed_notification != 0 {
            unsafe {
                (client.api.EOS_P2P_RemoveNotifyPeerConnectionClosed)(
                    client.p2p,
                    self.closed_notification,
                );
            }
            self.closed_notification = 0;
        }
        if self.notification != 0 {
            unsafe {
                (client.api.EOS_P2P_RemoveNotifyPeerConnectionRequest)(
                    client.p2p,
                    self.notification,
                );
            }
            self.notification = 0;
        }
        for peer in self.state.peers.drain(..) {
            close_peer(client, &peer);
        }
    }
}
fn reply(peer: &mut Peer, bytes: &[u8], now: Instant) -> Option<[u8; 13]> {
    let (kind, nonce) = decode(bytes)?;
    if now >= peer.expires || peer.replies >= 12 {
        return None;
    }
    if kind == 0
        && peer
            .last_hello
            .is_none_or(|at| now.duration_since(at) >= Duration::from_secs(1))
    {
        peer.last_hello = Some(now);
    } else if kind != 2 || peer.last_hello.is_none() || peer.replies >= 11 {
        return None;
    }
    peer.replies += 1;
    Some(packet(kind + 1, nonce))
}
fn send(client: &Client, peer: &mut Peer, bytes: &[u8]) {
    let result = unsafe {
        (client.api.EOS_P2P_SendPacket)(
            client.p2p,
            &EOS_P2P_SendPacketOptions {
                ApiVersion: EOS_P2P_SENDPACKET_API_LATEST as i32,
                LocalUserId: client.local,
                RemoteUserId: peer.id,
                SocketId: &peer.socket,
                Channel: CHANNEL,
                DataLengthBytes: bytes.len() as u32,
                Data: bytes.as_ptr().cast(),
                bAllowDelayedDelivery: 1,
                Reliability: EOS_EPacketReliability_EOS_PR_ReliableOrdered,
                bDisableAutoAcceptConnection: 1,
            },
        )
    };
    if result != EOS_EResult_EOS_Success
        && let Some(probe) = &mut peer.probe
    {
        probe.status = Status::Unavailable;
    }
}
fn close_peer(client: &Client, peer: &Peer) {
    unsafe {
        (client.api.EOS_P2P_CloseConnection)(
            client.p2p,
            &EOS_P2P_CloseConnectionOptions {
                ApiVersion: EOS_P2P_CLOSECONNECTION_API_LATEST as i32,
                LocalUserId: client.local,
                RemoteUserId: peer.id,
                SocketId: &peer.socket,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refreshed_discovery_connections_get_fresh_deadlines_and_closed_peers_are_removed() {
        let now = Instant::now();
        let local = ptr::without_provenance_mut(1);
        let remote = ptr::without_provenance_mut(2);
        let id = socket(&socket_name(&"a".repeat(32)));
        let mut state = State {
            local,
            host: Some(id),
            peers: Vec::new(),
            admissions: VecDeque::new(),
        };
        state.request(local, remote, &id, now);
        state.peers[0].accept = false;
        state.peers[0].replies = 12;
        let refresh = now + Duration::from_secs(19);
        state.request(local, remote, &id, refresh);
        assert_eq!(state.peers.len(), 1);
        assert_eq!(state.peers[0].expires, refresh + TIMEOUT);
        assert_eq!(
            reply(&mut state.peers[0], &packet(0, 9), refresh),
            Some(packet(1, 9))
        );
        assert_eq!(
            reply(&mut state.peers[0], &packet(2, 9), now + TIMEOUT),
            Some(packet(3, 9))
        );
        state.closed(local, remote, &socket("unrelated"));
        assert_eq!(state.peers.len(), 1);
        state.closed(local, remote, &id);
        assert!(state.peers.is_empty());
        state.request(local, remote, &id, now + TIMEOUT);
        assert_eq!(state.peers.len(), 1);
        assert_eq!(state.peers[0].replies, 0);
        state.host = None;
        state.peers[0].probe = Some(Probe::new(now).unwrap());
        state.closed(local, remote, &id);
        assert!(state.peers[0].probe.as_ref().unwrap().status == Status::Unavailable);
    }
    #[test]
    fn discovery_listener_bounds_admission_and_isolates_local_user_and_socket() {
        let now = Instant::now();
        let local = ptr::without_provenance_mut(1);
        let race = "a".repeat(32);
        let ping = socket(&socket_name(&race));
        let mut state = State {
            local,
            host: Some(ping),
            peers: Vec::new(),
            admissions: VecDeque::new(),
        };
        state.request(local, ptr::without_provenance_mut(2), &socket(&race), now);
        state.request(
            ptr::without_provenance_mut(3),
            ptr::without_provenance_mut(2),
            &ping,
            now,
        );
        state.request(local, local, &ping, now);
        assert!(state.peers.is_empty());
        for id in 2..100 {
            state.request(local, ptr::without_provenance_mut(id), &ping, now);
        }
        assert_eq!(state.peers.len(), 8);
        for second in 1..6 {
            for id in 2..100 {
                state.request(
                    local,
                    ptr::without_provenance_mut(id),
                    &ping,
                    now + Duration::from_secs(second),
                );
            }
        }
        assert_eq!(state.peers.len(), 32);
        let peer = &mut state.peers[0];
        assert!(reply(peer, &packet(2, 1), now).is_none());
        assert_eq!(reply(peer, &packet(0, 1), now), Some(packet(1, 1)));
        assert!(reply(peer, &packet(0, 1), now).is_none());
        assert_eq!(reply(peer, &packet(2, 1), now), Some(packet(3, 1)));
        for _ in 0..100 {
            reply(peer, &packet(2, 1), now);
        }
        assert!(peer.replies <= 12);
        assert!(reply(peer, &packet(0, 1), now + TIMEOUT).is_none());
        // A browser accepts only its already selected host/socket pairs.
        state.host = None;
        state.peers.clear();
        state.request(local, ptr::without_provenance_mut(2), &ping, now);
        assert!(state.peers.is_empty());
    }
}
