// One race frame owns one Bevy app. The parent lobby keeps the peer connections between races.
const el = (id) => document.getElementById(id);
const number = (n, max) => Number.isSafeInteger(n) && n >= 0 && n <= max;
const digest = (s) => typeof s === 'string' && /^[a-f0-9]{64}$/.test(s);
const buttons = new Map([
  ['ArrowUp', 1],
  ['KeyW', 1],
  ['ArrowDown', 2],
  ['KeyS', 2],
  ['ArrowLeft', 4],
  ['KeyA', 4],
  ['ArrowRight', 8],
  ['KeyD', 8],
]);
export class RoomRace {
  constructor(lobby, slot, members) {
    this.lobby = lobby;
    this.slot = slot;
    this.members = members;
    this.role = slot ? 'guest' : 'host';
    this.keys = new Set();
    this.inputs = new Map();
    this.grids = new Map();
    this.checked = new Set();
    this.contacts = new Map();
    this.queue = [];
    this.press = this.seq = this.tick = this.received = this.published = 0;
    this.expect(180000, 'Timed out waiting for the starting grids.');
    el('again').hidden = el('restart').hidden = true;
    el('release').disabled = true;
    el('release').textContent = 'Waiting for drivers';
    if (slot) el('end').textContent = 'Leave race';
    const key = (e, down) => {
      if (!this.started || this.localResult) return;
      if (
        e.code === 'Escape' &&
        down &&
        !e.repeat &&
        !e.defaultPrevented &&
        el('menu').hidden &&
        el('decision').hidden
      ) {
        this.setPaused(!this.paused);
        e.preventDefault();
        return;
      }
      if (!buttons.has(e.code) || (down && (this.paused || e.target !== el('game')))) return;
      if (down && !this.keys.has(e.code)) this.press |= buttons.get(e.code);
      if (down) this.keys.add(e.code);
      else this.keys.delete(e.code);
      if (!e.repeat) this.sendInput();
    };
    window.addEventListener('keydown', (e) => key(e, true), true);
    window.addEventListener('keyup', (e) => key(e, false), true);
    window.addEventListener('blur', () => {
      if (this.started) this.setPaused(true);
    });
    document.addEventListener('visibilitychange', () => {
      if (document.hidden && this.started) this.setPaused(true);
    });
    window.roomFailure = (reason) => this.lobby.fail(reason);
    window.roomState = (tick) => {
      this.tick = tick;
      return (
        (this.started ? 1 : 0) |
        (this.paused ? 2 : 0) |
        (this.endRequested || (this.final?.early && this.final.tick === tick) ? 4 : 0) |
        (this.lobby.closed ? 8 : 0) |
        (this.confirmed ? 16 : 0)
      );
    };
    window.roomControls = (tick) => {
      let command = this.paused ? 1 << 16 : this.held() | this.press;
      this.press = 0;
      for (let slot = 1; slot < this.lobby.setup.cars.length; slot++)
        if (!this.members.includes(slot)) command |= 1 << (20 + slot);
      for (const [slot, input] of this.inputs) {
        if (input.paused) command |= 1 << (16 + slot);
        else if (performance.now() - input.time <= 500 && tick - input.at <= 300)
          command |= (input.held | input.press) << (4 * slot);
        input.press = 0;
      }
      return command;
    };
    window.roomPublish = (first, commands) => {
      this.published = first + commands.length - 1;
      this.send({ op: 'ticks', first, commands: Array.from(commands) });
    };
    window.roomDrain = () => Uint32Array.from(this.queue.splice(0, 8));
    window.roomFinish = (tick, early, digest) => {
      this.localResult = { tick, early, digest };
      el('results').dataset.roomDigest = digest;
      this.expect(30000, 'Timed out confirming the finish.');
      if (!slot) {
        this.send({ op: 'finish', ...this.localResult });
        this.checkHostFinish();
      } else this.checkGuestFinish();
    };
  }
  expect(ms, message) {
    clearTimeout(this.deadline);
    this.deadline = setTimeout(() => this.lobby.fail(message), ms);
  }
  send(m) {
    this.lobby.sendRace(m);
  }
  loaded(hash) {
    this.grids.set(this.slot, hash);
    if (this.slot) this.send({ op: 'loaded', digest: hash });
    else this.checkGrids();
  }
  checkGrids() {
    if (this.grids.size !== this.members.length) return;
    if (new Set(this.grids.values()).size !== 1)
      return this.lobby.fail('Starting grids differ between drivers.');
    this.send({ op: 'grid', digest: this.grids.get(0) });
    this.onGrid();
  }
  onGrid() {
    this.ready = true;
    this.expect(300000, 'Timed out waiting for the host to start.');
    el('release').disabled = !!this.slot;
    el('release').textContent = this.slot ? 'Waiting for host' : 'Start race';
  }
  start() {
    this.started = true;
    clearTimeout(this.deadline);
    const peers = this.slot ? [0] : this.members.filter((s) => s !== 0);
    for (const s of peers) this.contacts.set(s, performance.now());
    this.timer = setInterval(() => {
      for (const t of this.contacts.values())
        if (performance.now() - t > 30000) return this.lobby.fail('Lost contact with a driver.');
      if (this.slot) this.sendInput();
    }, 100);
    el('game').focus();
  }
  receive(m, from) {
    this.contacts.set(from, performance.now());
    switch (m?.op) {
      case 'loaded':
        if (this.slot || this.ready || this.grids.has(from) || !digest(m.digest)) break;
        this.grids.set(from, m.digest);
        this.checkGrids();
        return;
      case 'grid':
        if (!this.slot || this.ready || !this.grids.has(this.slot) || m.digest !== this.grids.get(this.slot))
          break;
        this.onGrid();
        return;
      case 'start':
        if (!this.slot || !this.ready || this.started) break;
        this.start();
        return;
      case 'input': {
        const last = this.inputs.get(from);
        if (
          this.slot ||
          !this.started ||
          !number(m.n, 0xfffffffff) ||
          m.n <= (last?.n ?? 0) ||
          !number(m.at, this.published) ||
          !number(m.held, 15) ||
          !number(m.press, 15) ||
          typeof m.paused !== 'boolean'
        )
          break;
        if (!this.localResult && this.published - m.at <= 300)
          this.inputs.set(from, {
            ...m,
            press: m.paused ? 0 : (last?.press ?? 0) | m.press,
            time: performance.now(),
          });
        return;
      }
      case 'ticks':
        if (
          !this.slot ||
          !this.started ||
          this.final ||
          m.first !== this.received + 1 ||
          !Array.isArray(m.commands) ||
          !m.commands.length ||
          m.commands.length > 8 ||
          !m.commands.every((c) => number(c, 0xffffff)) ||
          this.queue.length + m.commands.length > 300
        )
          break;
        this.received += m.commands.length;
        this.queue.push(...m.commands);
        return;
      case 'finish':
        if (
          !this.slot ||
          !this.started ||
          this.final ||
          m.tick !== this.received ||
          typeof m.early !== 'boolean' ||
          !digest(m.digest)
        )
          break;
        this.final = m;
        this.checkGuestFinish();
        return;
      case 'checked':
        if (
          this.slot ||
          this.checked.has(from) ||
          !this.localResult ||
          m.digest !== this.localResult.digest ||
          m.tick !== this.localResult.tick
        )
          break;
        this.checked.add(from);
        this.checkHostFinish();
        return;
      case 'confirmed':
        if (!this.slot || !this.sentCheck || this.confirmed || m.digest !== this.localResult.digest) break;
        this.confirm();
        return;
    }
    throw Error('Invalid race message or different race state.');
  }
  checkGuestFinish() {
    if (!this.final || !this.localResult || this.sentCheck) return;
    if (this.final.tick !== this.localResult.tick || this.final.digest !== this.localResult.digest)
      return this.lobby.fail('Race states differ. The result could not be confirmed.');
    this.sentCheck = true;
    this.send({ op: 'checked', ...this.localResult });
  }
  checkHostFinish() {
    if (this.checked.size !== this.members.length - 1) return;
    this.send({ op: 'confirmed', digest: this.localResult.digest });
    this.confirm();
  }
  confirm() {
    this.confirmed = true;
    clearInterval(this.timer);
    clearTimeout(this.deadline);
  }
  held() {
    let value = 0;
    for (const k of this.keys) value |= buttons.get(k);
    return value;
  }
  sendInput() {
    if (!this.slot || !this.started || this.localResult) return;
    this.send({
      op: 'input',
      n: ++this.seq,
      at: this.tick,
      held: this.held(),
      press: this.press,
      paused: !!this.paused,
    });
    this.press = 0;
  }
  setPaused(value) {
    this.paused = value;
    this.keys.clear();
    this.press = 0;
    this.sendInput();
    if (!value) el('game').focus();
  }
  command(value) {
    if (value === 1 && !this.started) {
      if (!this.slot && this.ready) {
        this.send({ op: 'start' });
        this.start();
      }
    } else if (value === 1) this.setPaused(false);
    else if (value === 2) this.setPaused(true);
    else if (value === 7 && !this.slot) this.endRequested = true;
    else if (value === 7) this.lobby.leave();
  }
}
