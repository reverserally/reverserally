import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

// save.js, reached through pickers.js, registers page hooks on window when it
// loads. Node has no window, so provide one before importing the room modules.
globalThis.window ??= globalThis;
const { RaceRoom } = await import('../web/rooms.js');
const { initialSetup } = await import('../web/room-setup.js');

test('a fresh guest can start the next race in a retained lobby', () => {
  const catalog = { tracks: [{ grid_slots: 2 }], cars: [{ group: 'ReverseRally', path: 'cars.car' }] };
  const defaults = JSON.parse(readFileSync(new URL('../settings/default-settings.json', import.meta.url)));
  function room(joining) {
    return Object.assign(Object.create(RaceRoom.prototype), {
      catalog,
      setup: initialSetup(catalog, defaults),
      joining,
      slot: joining ? null : 0,
      members: [0],
      votes: [],
      round: 0,
      revision: 0,
      generation: 0,
      draw() {},
      showPage() {},
      openRound(generation) {
        this.racing = true;
        this.generation = generation;
        this.returns = new Set();
      },
    });
  }

  const host = room(false);
  const guest = room(true);
  let connected = false;
  host.link = {
    send(message) {
      if (connected) guest.receive(structuredClone(message), 0);
    },
  };
  host.vote(0, true);
  host.begin();
  host.returned(0);
  assert.equal(host.generation, 1);
  assert.equal(host.hasSeat(), true);

  connected = true;
  host.admitGuest(1);
  assert.equal(guest.slot, 1);
  host.vote(0, true);
  host.receive({ op: 'vote', revision: guest.revision, ready: true }, 1);
  assert.equal(host.canStart(), true);
  host.begin();
  assert.equal(guest.generation, 2);
  assert.equal(host.generation, guest.generation);
  assert.throws(() => guest.receive({ op: 'race', generation: 1 }, 0), /generation/);
});
