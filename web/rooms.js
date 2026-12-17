import { PeerLink } from './peer-link.js';
import { LobbyDirectory } from './lobbies.js';
import { carOptions, distance, driverName, editSetup, initialSetup, validateSetup } from './room-setup.js';
import { showThumb } from './pickers.js';

const el = (id) => document.getElementById(id);
const tokenPattern = /^[a-f0-9]{32}$/;
const index = (i, n) => Number.isInteger(i) && i >= 0 && i < n;

export class RaceRoom {
  constructor(catalog, defaults, showPage, unlock, pickCar) {
    this.catalog = catalog;
    this.showPage = showPage;
    this.unlock = unlock;
    this.pickCar = pickCar;
    this.setup = initialSetup(catalog, defaults);
    this.members = [0];
    this.votes = [];
    this.revision = 0;
    this.round = 0;
    this.generation = 0;
    this.invite = new URLSearchParams(location.hash.slice(1)).get('invite');
    this.joining = this.invite !== null;
    el('open-room').onclick = () => this.open();
    el('room-host').onclick = () => this.open(false);
    el('room-browse').onclick = () => this.open(true);
    el('room-visibility').onchange = () => this.open();
    el('connect-room').onclick = () => this.connect();
    el('leave-lobby').onclick = el('exit-room').onclick = el('lobby-leave').onclick = () => this.leave();
    el('host-edit').onclick = el('lobby-edit').onclick = () => this.edit();
    el('lobby-start').onclick = () => {
      if (this.canStart()) {
        this.round = 0;
        this.points = this.setup.cars.map(() => 0);
        this.begin();
      }
    };
    el('lobby-ready').onclick = () => {
      if (this.joining)
        this.send({ op: 'vote', revision: this.revision, ready: !this.votes.includes(this.slot) });
      else this.vote(0, !this.votes.includes(0));
    };
    el('lobby-visibility').onclick = () => {
      if (!this.joining && !this.racing) {
        this.publicHost = !this.publicHost;
        this.publish();
      }
    };
    el('copy-room').onclick = async () => {
      try {
        await navigator.clipboard.writeText(el('room-link').value);
        el('lobby-message').textContent = 'Invite copied.';
      } catch {
        el('room-link').hidden = false;
        el('room-link').select();
      }
    };
    window.addEventListener('hashchange', () => {
      const token = new URLSearchParams(location.hash.slice(1)).get('invite');
      if (token !== this.invite) location.reload();
    });
    window.addEventListener('pagehide', () => {
      this.closed = true;
      this.stopDirectory();
      this.link?.close();
    });
  }
  open(browse = false) {
    this.stopDirectory();
    this.showPage('room');
    this.browsing = browse && !this.joining;
    el('room-tabs').hidden = this.joining;
    el('room-host').setAttribute('aria-pressed', String(!this.browsing));
    el('room-browse').setAttribute('aria-pressed', String(this.browsing));
    el('room-heading').textContent = this.joining
      ? 'Join race'
      : this.browsing
        ? 'Public lobbies'
        : 'Host race';
    el('room-visibility-row').hidden = this.joining || this.browsing;
    el('host-setup').hidden = this.joining || this.browsing;
    const setup = this.setup;
    el('host-course').textContent =
      (setup.tracks.length > 1 ? 'Race 1 / ' + setup.tracks.length + ': ' : 'Track: ') +
      this.catalog.tracks[setup.tracks[0]].name;
    el('host-rules').textContent = [
      distance(setup),
      this.catalog.cars[setup.cars[0]].group,
      setup.cars.length + ' driver places',
    ].join('  |  ');
    el('room-list').hidden = !this.browsing;
    el('connect-room').hidden = this.browsing;
    el('connect-room').textContent = this.joining ? 'Join race' : 'Create lobby';
    el('room-info').textContent = '';
    if (this.browsing) this.startDirectory(null);
  }
  async readBuild() {
    if (!this.build) {
      const r = await fetch('room-build.txt', { cache: 'no-cache' });
      const build = r.ok && (await r.text()).trim();
      if (!/^[a-f0-9]{64}$/.test(build)) throw Error('The multiplayer build identifier is unavailable.');
      this.build = build;
    }
    return this.build;
  }
  stopDirectory() {
    this.directory?.close();
    this.directory = null;
  }
  async startDirectory(offer) {
    const status = el(offer ? 'lobby-message' : 'room-info');
    const directory = (this.directory = new LobbyDirectory(this.catalog, offer, (rows, message) => {
      if (this.directory !== directory) return;
      status.textContent = message;
      if (!offer) this.renderList(rows);
    }));
    status.textContent = offer ? 'Listing your public lobby...' : 'Looking for public lobbies...';
    if (!offer) this.renderList([]);
    try {
      await directory.start(await this.readBuild(), this.link?.options);
    } catch (e) {
      if (directory === this.directory) {
        this.stopDirectory();
        status.textContent = e.message;
      }
    }
  }
  renderList(rows) {
    const body = el('room-list').querySelector('tbody');
    body.replaceChildren();
    for (const entry of rows) {
      const row = body.insertRow();
      for (const v of [
        entry.token.slice(0, 6).toUpperCase(),
        this.catalog.tracks[entry.track].name,
        distance(entry),
        entry.count + ' / ' + entry.capacity,
      ])
        row.insertCell().textContent = v;
      const button = document.createElement('button');
      button.textContent = 'Join';
      button.onclick = () => {
        this.listed = true;
        this.joining = true;
        this.invite = entry.token;
        this.open();
        this.connect();
      };
      row.insertCell().append(button);
    }
  }
  async connect() {
    if (this.link || this.closed) return;
    this.unlock();
    el('connect-room').disabled =
      el('room-host').disabled =
      el('room-browse').disabled =
      el('room-visibility').disabled =
        true;
    this.stopDirectory();
    this.publicHost = !this.joining && el('room-visibility').value === 'public';
    this.slot = this.joining ? null : 0;
    el('host-edit').disabled = true;
    this.link = new PeerLink(this);
    this.timer = setTimeout(
      () => this.fail('Could not connect. The lobby may be closed or your network may require a TURN relay.'),
      35000
    );
    try {
      await this.readBuild();
      if (this.closed) return;
      this.token = this.joining ? this.invite : crypto.randomUUID().replaceAll('-', '');
      if (!tokenPattern.test(this.token)) throw Error('Invalid invite link.');
      el('room-info').textContent = 'Connecting to multiplayer...';
      await this.link.open(this.token, !this.joining);
    } catch (e) {
      this.fail(e.message);
    }
  }
  showInvite(token) {
    clearTimeout(this.timer);
    const url = new URL(location.href);
    url.hash = 'invite=' + token;
    el('room-link').value = url.href;
    this.showPage('lobby');
    this.publish();
  }
  freeSeat() {
    return this.setup.cars.findIndex((_, i) => !this.members.includes(i));
  }
  hasSeat() {
    return !this.closed && !this.racing && !this.editing && this.freeSeat() > 0;
  }
  admitGuest(slot) {
    this.members.push(slot);
    this.members.sort((a, b) => a - b);
    this.send({ op: 'seat', slot, generation: this.generation }, slot);
    this.change();
  }
  disconnected(slot) {
    const finalStandings = this.finished && this.round + 1 === this.setup.tracks.length;
    if (this.joining || (this.racing && !finalStandings))
      return this.fail('The other player left or the peer connection was lost.');
    this.members = this.members.filter((s) => s !== slot);
    if (this.racing) this.returned(slot);
    else this.change();
  }
  canStart() {
    return (
      !this.joining && !this.editing && !this.racing && this.members.every((s) => this.votes.includes(s))
    );
  }
  change() {
    ++this.revision;
    this.votes = [];
    this.publish();
  }
  vote(slot, ready) {
    if (this.editing || this.racing) return;
    this.votes = this.votes.filter((s) => s !== slot);
    if (ready) this.votes.push(slot);
    this.publish();
  }
  publish() {
    this.send({
      op: 'lobby',
      revision: this.revision,
      setup: this.setup,
      members: this.members,
      votes: this.votes,
      editing: !!this.editing,
      public: !!this.publicHost,
    });
    if (this.hasSeat() && this.publicHost) {
      const s = this.setup;
      const offer = {
        token: this.token,
        track: s.tracks[0],
        car: s.cars[0],
        unit: s.unit,
        length: s.length,
        count: this.members.length,
        capacity: s.cars.length,
      };
      if (this.directory) this.directory.advertise(offer);
      else this.startDirectory(offer);
    } else this.stopDirectory();
    this.draw();
  }
  draw() {
    const s = this.setup;
    el('lobby-title').textContent = (this.publicHost ? 'Public' : 'Private') + ' race lobby';
    el('lobby-visibility').hidden = this.joining;
    el('lobby-visibility').textContent = 'Visibility: ' + (this.publicHost ? 'Public' : 'Private');
    el('lobby-role').textContent = this.joining ? 'You are a guest' : 'You are hosting';
    el('lobby-track').textContent =
      (s.tracks.length === 1 ? 'Track: ' : 'Race ' + (this.round + 1) + ' / ' + s.tracks.length + ': ') +
      this.catalog.tracks[s.tracks[this.round]].name;
    el('lobby-rules').textContent = [
      distance(s),
      'Fuel ' + s.fuel_use + '%',
      'Tyres ' + s.tyre_wear + '%',
      'Damage ' + s.damage + '%',
      ...(s.reverse ? ['Reverse'] : []),
      this.catalog.cars[s.cars[0]].group,
    ].join('  |  ');
    const rows = s.cars.map((car, i) => {
      const row = document.createElement('div');
      row.className = 'lobby-driver';
      const name = document.createElement('span'),
        state = document.createElement('span'),
        img = document.createElement('img');
      const own = i === this.slot,
        human = this.members.includes(i);
      name.textContent = i + 1 + '. ' + driverName(i, human) + (own ? ' (you)' : i === 0 ? ' (host)' : '');
      state.textContent = human ? (this.votes.includes(i) ? 'Ready' : 'Not ready') : 'AI · Open slot';
      img.alt = '';
      showThumb(img, this.catalog.cars[car], i);
      const field = own ? document.createElement('select') : document.createElement('span');
      if (own) {
        field.id = 'room-car';
        field.setAttribute('aria-label', 'Your car');
        carOptions(field, this.catalog, car);
        field.disabled = !!this.editing || !!this.racing;
        field.onchange = () => this.choose(Number(field.value));
      } else field.textContent = this.catalog.cars[car].name;
      row.append(name, img, field, state);
      return row;
    });
    el('lobby-drivers').replaceChildren(...rows);
    el('lobby-ready').disabled = !!this.editing || !!this.racing;
    el('lobby-ready').textContent = this.votes.includes(this.slot) ? 'Not ready' : 'Ready';
    el('lobby-ready').setAttribute('aria-pressed', String(this.votes.includes(this.slot)));
    el('lobby-start').hidden = el('lobby-edit').hidden = el('copy-room').hidden = this.joining;
    el('lobby-start').disabled = !this.canStart();
    el('lobby-edit').disabled = el('lobby-visibility').disabled = !!this.racing;
    el('lobby-start').textContent = s.tracks.length > 1 ? 'Start series' : 'Start race';
    el('lobby-message').textContent = this.editing
      ? 'The host is editing the setup.'
      : this.racing
        ? 'Waiting for the other drivers to continue.'
        : this.seriesResult ||
          (this.votes.length === this.members.length
            ? this.joining
              ? 'Waiting for the host to start.'
              : 'All drivers ready.'
            : 'Choose your car and mark yourself ready.');
  }
  choose(car) {
    if (this.joining) this.send({ op: 'car', revision: this.revision, car });
    else this.applyCar(this.slot, car);
  }
  applyCar(slot, car) {
    if (
      !index(car, this.catalog.cars.length) ||
      this.catalog.cars[car].path !== this.catalog.cars[this.setup.cars[0]].path
    )
      throw Error('Choose a car from the lobby pack.');
    if (this.setup.cars[slot] === car) return;
    this.setup.cars[slot] = car;
    this.change();
  }
  edit() {
    if (this.joining || this.racing || this.editing) return;
    this.editing = true;
    if (this.link) this.change();
    this.showPage('room-editor');
    editSetup(this.catalog, this.setup, this.members, this.pickCar, (draft) => {
      if (draft) this.setup = draft;
      this.editing = false;
      this.round = 0;
      this.seriesResult = '';
      if (!this.link) return this.open();
      this.showPage('lobby');
      this.change();
    });
  }
  receive(m, from) {
    if (m.op === 'error') return this.fail(String(m.message).slice(0, 200), false);
    if (m.op === 'race') {
      if (!this.racing || m.generation !== this.generation) throw Error('Unexpected race generation.');
      if (!this.joining && this.finished && m.data?.op === 'input') return;
      if (this.game) this.game.receive(m.data, from);
      else if (this.pending.length < 4 && m.data?.op === 'loaded') this.pending.push([m.data, from]);
      else throw Error('Unexpected message before the starting grid.');
      return;
    }
    if (!this.joining) {
      if (m.op === 'returned' && this.racing && m.generation === this.generation && this.finished)
        return this.returned(from);
      if (!['car', 'vote'].includes(m.op)) throw Error('Unexpected guest lobby action.');
      if (m.revision !== this.revision || this.editing || this.racing) return;
      if (m.op === 'car') this.applyCar(from, m.car);
      else if (typeof m.ready === 'boolean') this.vote(from, m.ready);
      return;
    }
    switch (m.op) {
      case 'seat':
        if (
          this.slot !== null ||
          !index(m.slot - 1, 3) ||
          !Number.isSafeInteger(m.generation) ||
          m.generation < 0
        )
          break;
        this.generation = m.generation;
        this.slot = m.slot;
        return;
      case 'lobby': {
        const s = validateSetup(m.setup, this.catalog);
        if (
          this.racing ||
          !Number.isSafeInteger(m.revision) ||
          m.revision < this.revision ||
          !Array.isArray(m.members) ||
          m.members[0] !== 0 ||
          !m.members.includes(this.slot) ||
          m.members.length > s.cars.length ||
          new Set(m.members).size !== m.members.length ||
          !m.members.every((i) => index(i, s.cars.length)) ||
          !Array.isArray(m.votes) ||
          m.votes.length > 4 ||
          !m.votes.every((i) => m.members.includes(i)) ||
          typeof m.editing !== 'boolean' ||
          typeof m.public !== 'boolean'
        )
          break;
        clearTimeout(this.timer);
        this.setup = s;
        this.revision = m.revision;
        this.members = m.members;
        this.votes = m.votes;
        this.editing = m.editing;
        this.publicHost = m.public;
        this.showPage('lobby');
        this.draw();
        return;
      }
      case 'round':
        if (
          this.editing ||
          m.revision !== this.revision ||
          m.generation !== this.generation + 1 ||
          !this.members.every((i) => this.votes.includes(i)) ||
          m.round !== (this.racing ? this.round + 1 : 0) ||
          !index(m.round, this.setup.tracks.length) ||
          !Number.isInteger(m.seed) ||
          m.seed < 0 ||
          m.seed > 0xffffffff ||
          !Array.isArray(m.grid) ||
          m.grid.length !== this.setup.cars.length ||
          new Set(m.grid).size !== m.grid.length ||
          !m.grid.every((i) => index(i, m.grid.length)) ||
          (this.racing && !this.localReturned)
        )
          break;
        this.round = m.round;
        if (!m.round) this.points = this.setup.cars.map(() => 0);
        this.openRound(m.generation, m.grid, m.seed);
        return;
      case 'back':
        if (!this.racing || !this.localReturned || m.generation !== this.generation) break;
        this.endSeries();
        return;
    }
    throw Error('Invalid lobby update.');
  }
  begin() {
    const grid = this.setup.cars.map((_, i) => i);
    if (this.round && this.setup.order === 'random') {
      const draw = crypto.getRandomValues(new Uint32Array(grid.length));
      grid.sort((a, b) => draw[a] - draw[b]);
    } else if (this.round)
      grid.sort((a, b) =>
        this.setup.order === 'points' ? this.points[b] - this.points[a] : this.points[a] - this.points[b]
      );
    const seed = crypto.getRandomValues(new Uint32Array(1))[0];
    this.send({
      op: 'round',
      round: this.round,
      revision: this.revision,
      generation: this.generation + 1,
      grid,
      seed,
    });
    if (!this.closed) this.openRound(this.generation + 1, grid, seed);
  }
  openRound(generation, grid, seed) {
    this.stopDirectory();
    this.generation = generation;
    this.racing = true;
    this.roundMembers = this.members.slice();
    this.finished = false;
    this.localReturned = false;
    this.returns = new Set();
    this.game = null;
    this.pending = [];
    this.frame = document.createElement('iframe');
    this.frame.id = 'room-game';
    this.frame.title = 'ReverseRally race';
    this.frame.allow = 'autoplay; fullscreen';
    const url = new URL('.', location.href);
    url.hash = 'room-round';
    this.frame.src = url.href;
    window.attachRoomRound = (w, create) => {
      if (w !== this.frame?.contentWindow || this.closed || this.game) throw Error('Unexpected race frame.');
      clearTimeout(this.timer);
      this.game = create(this, this.slot, this.members);
      for (const [m, from] of this.pending) this.game.receive(m, from);
      this.pending = [];
      return { setup: this.setup, round: this.round, members: this.members, slot: this.slot, grid, seed };
    };
    document.body.append(this.frame);
    this.timer = setTimeout(() => {
      if (!this.game) this.fail('Could not open the race.');
    }, 30000);
    this.frame.focus();
  }
  sendRace(data) {
    if (data.op === 'confirmed') this.finished = true;
    this.send({ op: 'race', generation: this.generation, data });
  }
  finishScreen(rows) {
    if (this.scored === this.generation) return;
    this.scored = this.generation;
    for (const { slot, points } of rows) this.points[slot] += points;
    if (this.setup.tracks.length === 1) return '';
    const scores = this.points
      .map((points, i) => ({ name: driverName(i, this.roundMembers.includes(i)), points }))
      .sort((a, b) => b.points - a.points);
    this.seriesResult = 'Series standings: ' + scores.map((d) => d.name + ' ' + d.points + ' p').join(' · ');
    return this.seriesResult;
  }
  continueRace() {
    if (!this.game?.confirmed || this.localReturned) return;
    this.localReturned = true;
    this.game = null;
    this.audio()?.silence();
    this.frame.remove();
    this.frame = null;
    this.showPage('lobby');
    this.draw();
    if (this.joining) this.send({ op: 'returned', generation: this.generation });
    else this.returned(0);
  }
  returned(slot) {
    this.returns.add(slot);
    if (!this.members.every((s) => this.returns.has(s))) return;
    if (this.round + 1 < this.setup.tracks.length) {
      this.round++;
      this.begin();
    } else {
      this.send({ op: 'back', generation: this.generation });
      this.endSeries();
      this.change();
    }
  }
  endSeries() {
    this.racing = false;
    this.round = 0;
    this.votes = [];
    this.showPage('lobby');
    this.draw();
  }
  send(msg, slot) {
    if (this.closed) return;
    try {
      this.link.send(msg, slot);
    } catch (e) {
      this.fail(e.message, false);
    }
  }
  fail(message, notify = true) {
    if (this.closed) return;
    this.closed = true;
    clearTimeout(this.timer);
    this.stopDirectory();
    if (notify)
      try {
        this.link?.send({ op: 'error', message });
      } catch {}
    this.link?.close();
    this.audio()?.silence();
    this.frame?.remove();
    el('loading').hidden = true;
    el('menu').inert = true;
    el('room-reason').textContent = message;
    el('room-closed').hidden = false;
    el('exit-room').focus();
  }
  leave() {
    this.stopDirectory();
    if (!this.link && !this.joining) {
      this.showPage('home');
      return;
    }
    this.closed = true;
    this.link?.close();
    history.replaceState(null, '', location.pathname);
    location.reload();
  }
}
