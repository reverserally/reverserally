// PeerServer introduces the browsers. Game messages use one reliable, ordered data channel.
const label = 'reverserally-private-race-v1';
const full = 'This invite is full, expired or closed.';

async function iceConfig() {
  const response = await fetch('room-network.json', { cache: 'no-cache' });
  if (!response.ok) throw Error('Could not load the game’s multiplayer configuration.');
  const { iceServers, turnCredentialsUrl } = await response.json();
  if (!Array.isArray(iceServers)) throw Error('Invalid multiplayer connection settings.');
  if (turnCredentialsUrl) {
    const url = new URL(turnCredentialsUrl, location.href);
    if (url.protocol !== 'https:') throw Error('The relay credential service needs HTTPS.');
    const reply = await fetch(url, {
      cache: 'no-store',
      credentials: 'omit',
      referrerPolicy: 'no-referrer',
      signal: AbortSignal.timeout(10000),
    });
    if (!reply.ok) throw Error('The game’s relay credential service is unavailable.');
    const credentials = await reply.json();
    const servers = Array.isArray(credentials) ? credentials : credentials?.iceServers;
    if (!Array.isArray(servers) || !servers.length) throw Error('Invalid relay configuration.');
    iceServers.push(...servers);
  }
  return { iceServers };
}

export async function peerOptions() {
  const [config] = await Promise.all([iceConfig(), import('./vendor/peerjs.min.js')]);
  return { secure: true, config };
}

export class PeerLink {
  constructor(room) {
    this.room = room;
    this.pending = new Map();
    this.connections = new Map();
  }

  async open(token, hosting) {
    this.token = token;
    this.hosting = hosting;
    const [hash, options] = await Promise.all([
      crypto.subtle.digest('SHA-256', new TextEncoder().encode(token)),
      peerOptions(),
    ]);
    if (this.closed) return;
    // The signaling address can be public. Admission needs the separate secret in the invite.
    const address =
      'rr1-' + Array.from(new Uint8Array(hash), (b) => b.toString(16).padStart(2, '0')).join('');
    this.options = options;
    const peer = (this.peer = new window.peerjs.Peer(hosting ? address : crypto.randomUUID(), options));
    peer.on('error', (error) => {
      if (this.closed || this.connections.size) return;
      if (error.type === 'peer-unavailable') this.room.fail(full);
      else if (!hosting || !peer.open) this.room.fail('Could not reach multiplayer matchmaking. Try again.');
    });
    peer.on('disconnected', () => {
      if (!this.connections.size && !this.closed)
        this.room.fail('Lost the connection to multiplayer matchmaking.');
    });
    peer.on('connection', (connection) => {
      if (
        !hosting ||
        connection.label !== label ||
        connection.serialization !== 'raw' ||
        this.pending.size >= 4
      ) {
        connection.close();
        return;
      }
      this.attach(connection);
    });
    peer.on('call', (call) => call.close());
    peer.on('open', () => {
      if (hosting) this.room.showInvite(token);
      else this.attach(peer.connect(address, { label, serialization: 'raw', reliable: true }));
    });
  }

  attach(connection) {
    const timeout = setTimeout(() => {
      this.pending.delete(connection);
      connection.close();
    }, 25000);
    this.pending.set(connection, timeout);
    const release = () => {
      clearTimeout(this.pending.get(connection));
      this.pending.delete(connection);
    };
    let slot = this.hosting ? null : 0;
    let rejected = false;
    const reject = (message) => {
      rejected = true;
      release();
      if (connection.open) connection.send(JSON.stringify({ op: 'error', message }));
      // Let the rejection reach the guest before closing the underlying SCTP connection.
      this.pending.set(
        connection,
        setTimeout(() => {
          release();
          connection.close();
        }, 1000)
      );
    };
    connection.on('open', () => {
      if (this.hosting) {
        if (!this.room.hasSeat()) reject(full);
      } else {
        release();
        this.connections.set(0, connection);
        this.send({
          op: 'join',
          token: this.token,
          build: this.room.build,
          listed: !!this.room.listed,
        });
      }
    });
    let since = performance.now(),
      count = 0;
    connection.on('data', (raw) => {
      if (this.closed || rejected) return;
      try {
        const now = performance.now();
        if (now - since >= 1000) {
          since = now;
          count = 0;
        }
        if (++count > 240 || typeof raw !== 'string' || raw.length > 2048)
          throw Error('Invalid multiplayer message.');
        const msg = JSON.parse(raw);
        if (this.hosting && slot === null) {
          if (
            !this.room.hasSeat() ||
            !this.pending.has(connection) ||
            msg?.op !== 'join' ||
            msg.token !== this.token ||
            (msg.listed && !this.room.publicHost)
          )
            return reject(full);
          if (msg.build !== this.room.build)
            return reject('Game builds differ. Reload the game and create a new invite.');
          release();
          slot = this.room.freeSeat();
          this.connections.set(slot, connection);
          this.room.admitGuest(slot);
        } else {
          if (this.connections.get(slot) !== connection) throw Error('Unexpected multiplayer connection.');
          this.room.receive(msg, slot);
        }
      } catch (error) {
        if (this.connections.get(slot) === connection) {
          if (this.hosting) connection.close();
          else this.room.fail(error.message);
        } else reject('Invalid multiplayer invitation.');
      }
    });
    const lost = () => {
      release();
      if (!this.closed && this.connections.get(slot) === connection) {
        this.connections.delete(slot);
        this.room.disconnected(slot);
      } else if (!this.closed && !this.hosting && !this.connections.size) this.room.fail(full);
    };
    connection.on('close', lost);
    connection.on('error', () => {
      lost();
      connection.close();
    });
  }

  send(message, slot) {
    const peers = slot === undefined ? this.connections.values() : [this.connections.get(slot)];
    const text = JSON.stringify(message);
    for (const connection of peers) {
      if (
        !connection?.open ||
        connection.dataChannel.readyState !== 'open' ||
        connection.dataChannel.bufferedAmount > 65536
      )
        throw Error('The peer connection stopped responding.');
      connection.send(text);
    }
  }

  close() {
    this.closed = true;
    for (const timer of this.pending.values()) clearTimeout(timer);
    this.pending.clear();
    this.peer?.destroy();
  }
}
