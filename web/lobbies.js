// One waiting public host holds the directory address. The remaining hosts re-register on handover.
import { peerOptions } from './peer-link.js';

const label = 'reverserally-public-lobbies-v1';
const heartbeat = 8000;
const lease = 30000;
const limit = 48;
const index = (value, count) => Number.isInteger(value) && value >= 0 && value < count;

export class LobbyDirectory {
  constructor(catalog, offer, update) {
    this.catalog = catalog;
    this.offer = offer;
    this.update = update;
    this.members = new Map();
  }
  async start(build, options) {
    const site = new URL('.', location.href).href;
    const [hash, network] = await Promise.all([
      crypto.subtle.digest('SHA-256', new TextEncoder().encode(site + '#' + build)),
      options || peerOptions(),
    ]);
    if (this.closed) return;
    this.address =
      'rr-lobbies-1-' + Array.from(new Uint8Array(hash), (b) => b.toString(16).padStart(2, '0')).join('');
    this.network = network;
    this.open(!!this.offer);
  }
  reset() {
    clearTimeout(this.retry);
    clearInterval(this.timer);
    const peer = this.peer;
    this.peer = this.uplink = null;
    this.members.clear();
    peer?.destroy();
  }
  close() {
    this.closed = true;
    this.reset();
  }
  later(status) {
    this.reset();
    if (this.closed) return;
    this.update([], status);
    const delay = (this.offer ? 1500 : 6500) + Math.random() * 1200;
    this.retry = setTimeout(() => this.open(!!this.offer), delay);
  }
  open(lead) {
    this.reset();
    if (this.closed) return;
    const peer = (this.peer = new window.peerjs.Peer(
      lead ? this.address : crypto.randomUUID(),
      this.network
    ));
    let seen = Date.now();
    let link;
    peer.on('error', (e) => {
      if (this.peer !== peer) return;
      if (lead && e.type === 'unavailable-id') return this.open(false);
      // PeerJS reports failed offers to the peer as well as individual connections.
      if (lead && peer.open && e.type === 'peer-unavailable') return;
      this.later(
        !this.offer && e.type === 'peer-unavailable'
          ? 'No public lobbies.'
          : 'Reconnecting to public lobbies...'
      );
    });
    peer.on('disconnected', () => {
      if (this.peer === peer) this.later('Reconnecting to public lobbies...');
    });
    peer.on('call', (call) => call.close());
    peer.on('connection', (conn) => {
      if (!lead || conn.label !== label || conn.serialization !== 'raw' || this.members.size >= limit)
        return conn.close();
      this.accept(peer, conn);
    });
    peer.on('open', () => {
      if (this.peer !== peer) return;
      if (lead) {
        this.update([], 'Public lobby listed. Waiting for a driver.');
        return;
      }
      link = this.uplink = peer.connect(this.address, { label, serialization: 'raw', reliable: true });
      link.on('open', () => {
        if (this.peer === peer) this.request(link);
      });
      link.on('data', (raw) => {
        if (this.peer !== peer) return;
        try {
          if (typeof raw !== 'string' || raw.length > 12000) throw Error();
          const msg = JSON.parse(raw);
          if (this.offer && msg.op === 'listed') {
            this.update([], 'Public lobby listed. Waiting for a driver.');
          } else if (
            !this.offer &&
            msg.op === 'list' &&
            Array.isArray(msg.rooms) &&
            msg.rooms.length <= limit + 1
          ) {
            const rows = msg.rooms.map((entry) => this.entry(entry));
            if (new Set(rows.map((e) => e.token)).size !== rows.length) throw Error();
            this.update(rows, rows.length ? '' : 'No public lobbies.');
          } else throw Error();
          seen = Date.now();
        } catch {
          this.later('Could not read the public lobby list. Retrying...');
        }
      });
      const lost = () => {
        if (this.peer === peer) this.later('Updating public lobbies...');
      };
      link.on('close', lost);
      link.on('error', lost);
    });
    this.timer = setInterval(() => {
      if (lead && peer.open) {
        for (const [conn, member] of this.members)
          if (Date.now() - member.seen > lease) {
            this.remove(conn);
            conn.close();
          }
      } else if (Date.now() - seen > lease) this.later('Reconnecting to public lobbies...');
      else if (link?.open) this.request(link);
    }, heartbeat);
  }
  advertise(offer) {
    this.offer = offer;
    if (this.uplink?.open) this.request(this.uplink);
    else this.broadcast();
  }
  request(conn) {
    this.write(conn, this.offer ? { op: 'advertise', room: this.offer } : { op: 'browse' });
  }
  entry(raw) {
    if (
      !raw ||
      typeof raw.token !== 'string' ||
      !/^[a-f0-9]{32}$/.test(raw.token) ||
      !index(raw.track, this.catalog.tracks.length) ||
      !index(raw.car, this.catalog.cars.length) ||
      !['laps', 'minutes', 'kilometers'].includes(raw.unit) ||
      !index(raw.length - 1, 999) ||
      !index(raw.capacity - 1, 4) ||
      !index(raw.count - 1, raw.capacity - 1)
    )
      throw Error('Invalid lobby listing.');
    const { token, track, car, unit, length, count, capacity } = raw;
    return { token, track, car, unit, length, count, capacity };
  }
  write(conn, msg) {
    if (!conn.open || conn.dataChannel.bufferedAmount > 32768) {
      conn.close();
      return;
    }
    conn.send(JSON.stringify(msg));
  }
  list() {
    const rooms = [this.offer];
    for (const member of this.members.values()) if (member.room) rooms.push(member.room);
    return { op: 'list', rooms };
  }
  broadcast() {
    const msg = this.list();
    for (const [conn, member] of this.members) if (member.watching) this.write(conn, msg);
  }
  remove(conn) {
    const room = this.members.get(conn)?.room;
    this.members.delete(conn);
    if (room) this.broadcast();
  }
  accept(peer, conn) {
    const member = { seen: Date.now(), lastRequest: 0 };
    this.members.set(conn, member);
    const remove = () => {
      if (this.peer === peer) this.remove(conn);
    };
    conn.on('error', () => {
      remove();
      conn.close();
    });
    conn.on('close', remove);
    conn.on('data', (raw) => {
      if (this.peer !== peer || !this.members.has(conn)) return;
      try {
        const now = Date.now();
        if (now - member.lastRequest < 500) return;
        if (typeof raw !== 'string' || raw.length > 256) throw Error();
        member.seen = member.lastRequest = now;
        const msg = JSON.parse(raw);
        if (msg.op === 'browse' && !member.room) {
          member.watching = true;
          this.write(conn, this.list());
        } else if (msg.op === 'advertise' && !member.watching) {
          const room = this.entry(msg.room);
          if (member.room) {
            if (member.room.token !== room.token) throw Error();
            if (JSON.stringify(member.room) !== JSON.stringify(room)) {
              member.room = room;
              this.broadcast();
            }
          } else {
            if (this.list().rooms.some((r) => r.token === room.token)) throw Error();
            member.room = room;
            this.broadcast();
          }
          this.write(conn, { op: 'listed' });
        } else throw Error();
      } catch {
        remove();
        conn.close();
      }
    });
  }
}
