// Install Playwright and Chromium under .tools/wasm-browser before running.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { chromium } = require(path.resolve('.tools/wasm-browser/node_modules/playwright'));
const base = process.argv[2] || 'http://127.0.0.1:8080/';
const natural = process.argv.includes('--natural');
const four = process.argv.includes('--four');
const series = process.argv.includes('--series');
const relay = process.argv.includes('--relay');
const listed = process.argv.includes('--public');
fs.mkdirSync('output', { recursive: true });
const output = fs.mkdtempSync('output/wasm-rooms-');
const browsers = [];
const errors = [];
async function player() {
  const browser = await chromium.launch({
    headless: true,
    ...(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {}),
  });
  browsers.push(browser);
  const context = await browser.newContext({ viewport: { width: 1100, height: 800 } });
  await context.addInitScript((forceRelay) => {
    window.raceDiagnostics = true;
    window.racePeers = [];
    window.RTCPeerConnection = class extends RTCPeerConnection {
      constructor(config, ...rest) {
        super(forceRelay ? { ...config, iceTransportPolicy: 'relay' } : config, ...rest);
        window.racePeers.push(this);
      }
    };
    window.signalSockets = [];
    window.WebSocket = class extends WebSocket {
      constructor(...args) {
        super(...args);
        if (new URL(this.url).hostname === '0.peerjs.com') window.signalSockets.push(this);
      }
    };
  }, relay);
  const page = await context.newPage();
  page.on('pageerror', (e) => {
    console.error(e);
    errors.push(e.message);
  });
  page.on('console', (m) => {
    if (m.type() === 'error') console.error(m.text().slice(0, 200));
  });
  return page;
}
const snapshot = (page) => page.locator('#state').textContent().then(JSON.parse);
async function wait(page, test, timeout = 120000) {
  await page.waitForFunction(test, null, { timeout });
  const reason = await page.locator('#room-reason').textContent();
  if (reason) throw Error(reason);
}
(async () => {
  const host = await player(),
    guest = await player();
  if (series) {
    // A guest without cross-origin isolation must admit and finish the same race.
    const home = new URL(base);
    await guest.context().route(url => url.origin === home.origin && url.pathname === home.pathname, async route => {
      const response = await route.fetch();
      const headers = response.headers();
      delete headers['cross-origin-opener-policy'];
      delete headers['cross-origin-embedder-policy'];
      await route.fulfill({ response, headers });
    });
  }
  if (!natural) {
    await guest.addInitScript(() => {
      const send = RTCDataChannel.prototype.send;
      RTCDataChannel.prototype.send = function (text) {
        if (JSON.parse(text).data?.op !== 'input') return send.call(this, text);
        setTimeout(() => {
          if (this.readyState === 'open') send.call(this, text);
        }, 150);
      };
    });
  }
  await host.addInitScript(() => {
    const record = (window.roomCapture = { commands: [] });
    const send = RTCDataChannel.prototype.send;
    RTCDataChannel.prototype.send = function (text) {
      const message = JSON.parse(text).data || {};
      if (message.op === 'ticks' && message.first === record.commands.length + 1)
        record.commands.push(...message.commands);
      if (message.op === 'finish')
        Object.assign(record, { early: message.early, tick: message.tick, digest: message.digest });
      return send.call(this, text);
    };
    window.Worker = class extends Worker {
      constructor(...args) {
        super(...args);
        this.addEventListener('message', ({ data }) => {
          if (data.digest && data.bytes) top.roomGrid = data.bytes;
        });
      }
    };
  });
  await host.goto(base);
  await host.locator('#open-room').click();
  async function waitingHost(isPublic) {
    const page = await host.context().newPage();
    await page.goto(base);
    await page.locator('#open-room').click();
    if (isPublic) await page.locator('#room-visibility').selectOption('public');
    await page.locator('#connect-room').click();
    await page.locator('#lobby-edit').waitFor();

    return page;
  }
  const first = listed ? await waitingHost(true) : null;
  const privateHost = listed ? await waitingHost(false) : null;
  if (listed) await host.locator('#room-visibility').selectOption('public');
  await host.locator('#host-edit').click();
  await host.locator('#room-edit-order').click();
  await host.locator('#room-course').selectOption({ label: 'Aragon' });
  await host.locator('#room-replace').click();
  if (series) {
    await host.locator('#room-course').selectOption({ label: 'Mandalika' });
    await host.locator('#room-add-track').click();
  }
  await host.locator('#order-dialog [data-close]').click();
  await host.getByRole('button', { name: 'Choose player car', exact: true }).click();
  await host.locator('#pick-pack').selectOption({ label: 'Aeon Cars' });
  await host.locator('#pick-choose').click();
  await host.locator('#room-laps').fill('1');
  if (four) {
    await host.locator('#room-unit').selectOption('kilometers');
    await host.locator('#room-reverse').check();
  }
  if (!four && !series) {
    await host.getByRole('button', { name: 'Remove #4', exact: true }).click();
    await host.getByRole('button', { name: 'Remove #3', exact: true }).click();
  }
  await host.screenshot({ path: path.join(output, 'lobby-setup.png') });
  await host.locator('#room-rules-tab').click();
  await host.locator('#room-fuel_use').fill('1');
  await host.locator('#room-tyre_wear').fill('3');
  await host.locator('#room-damage').fill('5');
  await host.locator('#room-time').selectOption('960');
  await host.locator('#room-weather').selectOption('scenario');
  await host.locator('#room-preset').selectOption('light_rain');
  await host.locator('#room-scenario').selectOption('showers');
  await host.locator('#room-slipstream').selectOption('low');
  await host.screenshot({ path: path.join(output, 'lobby-rules.png') });
  await host.locator('#room-points-tab').click();
  await host.locator('#award-0').fill('18');
  await host.locator('#award-fastest_lap').fill('3');
  await host.screenshot({ path: path.join(output, 'lobby-points.png') });
  await host.locator('#room-points-pane [data-close]').click();
  await host.locator('#room-start-order').selectOption('points_reversed');
  await host.locator('#room-apply').click();
  await host.locator('#connect-room').click();
  await host.locator('#lobby-edit').waitFor();
  const invite = await host.locator('#room-link').inputValue();
  await host.screenshot({ path: path.join(output, 'invite.png') });
  if (!natural) {
    const stale = await guest.context().newPage();
    await stale.route('**/room-build.txt', (route) => route.fulfill({ body: '0'.repeat(64) }));
    await stale.goto(invite);
    await stale.locator('#connect-room').click();
    await stale.locator('#room-closed').waitFor();
    assert.match(await stale.locator('#room-reason').textContent(), /builds differ/);
    await stale.close();
  }
  if (listed) {
    const key = (link) =>
      new URLSearchParams(new URL(link).hash.slice(1)).get('invite').slice(0, 6).toUpperCase();
    const mainId = key(invite);
    const firstId = key(await first.locator('#room-link').inputValue());
    const privateId = key(await privateHost.locator('#room-link').inputValue());
    async function browse(page) {
      await page.goto(base);
      await page.locator('#open-room').click();
      await page.locator('#room-browse').click();
    }
    const row = (page, id) => page.getByRole('row').filter({ hasText: id });
    await browse(guest);
    await row(guest, mainId).waitFor();
    await row(guest, firstId).waitFor();
    assert.equal(await row(guest, privateId).count(), 0);
    await guest.screenshot({ path: path.join(output, 'public-lobbies.png') });
    await first.close();
    await row(guest, firstId).waitFor({ state: 'detached' });
    await row(guest, mainId).waitFor();
    const observer = await guest.context().newPage();
    await browse(observer);
    await row(observer, mainId).waitFor();
    await guest.bringToFront();
    await row(guest, mainId).getByRole('button', { name: 'Join' }).click();
    if (!four && !series) await row(observer, mainId).waitFor({ state: 'detached' });
    await observer.close();
    await privateHost.close();
  } else {
    await guest.goto(invite);
    await guest.locator('#connect-room').click();
  }
  if (series) assert.equal(await guest.evaluate(() => crossOriginIsolated), false);
  await guest.locator('#lobby-ready').click();
  await host.getByText('Ready', { exact: true }).first().waitFor();
  const additional = [];
  if (four)
    for (let i = 2; i < 4; i++) {
      const page = await player();
      await page.goto(invite);
      await page.locator('#connect-room').click();
      await page.locator('#lobby-ready').waitFor();
      additional.push(page);
    }
  const pages = [host, guest, ...additional];
  await host.locator('#lobby-edit').click();
  await host.locator('#room-rules-tab').click();
  await host.locator('#room-damage').fill('7');
  await host.locator('#room-apply').click();
  await guest.getByText(/Damage 7%/).waitFor();
  assert.equal(await guest.locator('#lobby-ready').textContent(), 'Ready');
  assert.equal(await host.locator('#lobby-start').isDisabled(), true);
  await guest.locator('#room-car').selectOption({ index: 1 });
  await host
    .locator('.lobby-driver')
    .nth(1)
    .getByText(await guest.locator('#room-car option:checked').textContent(), { exact: true })
    .waitFor();
  for (const page of pages) await page.locator('#lobby-ready').click();
  await host.screenshot({ path: path.join(output, 'lobby-ready.png') });
  if (!series || four) {
    const extra = await guest.context().newPage();
    await extra.goto(invite);
    await extra.locator('#connect-room').click();
    await extra.locator('#room-closed').waitFor();
    assert.match(await extra.locator('#room-reason').textContent(), /full/);
    await extra.close();
  }
  await guest.bringToFront();
  await host.locator('#lobby-start').click();
  const frames = await Promise.all(
    pages.map(async (page) => {
      await wait(
        page,
        () =>
          document.querySelector('#room-game')?.contentDocument?.querySelector('#state')?.textContent ||
          document.querySelector('#room-reason').textContent
      );
      return (await page.locator('#room-game').elementHandle()).contentFrame();
    })
  );
  const [hostFrame, guestFrame] = frames;
  await hostFrame.waitForFunction(() => !document.querySelector('#release').disabled);
  assert.equal(await guestFrame.locator('#release').isDisabled(), true);
  if (!natural && !series)
    for (const page of pages) {
      assert(await page.evaluate(() => window.signalSockets.length > 0));
      await page.evaluate(() => window.signalSockets.forEach((s) => s.close()));
    }
  const initial = await Promise.all(frames.map(snapshot));
  assert.deepEqual(
    initial.map((s) => s.slot),
    pages.map((_, i) => i)
  );
  assert(initial.every((s) => s.tick === 0));
  await hostFrame.locator('#release').click();
  await wait(
    guestFrame,
    () =>
      Number(JSON.parse(document.querySelector('#state').textContent).tick) > 3 ||
      document.querySelector('#room-reason').textContent
  );
  await Promise.all(pages.map((p) => p.keyboard.down('ArrowUp')));
  await wait(
    guestFrame,
    () =>
      JSON.parse(document.querySelector('#state').textContent).tick >= 135 ||
      document.querySelector('#room-reason').textContent
  );
  await Promise.all(pages.map((p) => p.keyboard.up('ArrowUp')));
  const driving = await Promise.all(frames.map(snapshot));
  for (let i = 0; i < pages.length; i++)
    assert.notDeepEqual(driving[i].human, initial[i].human, 'Driver ' + i + ' did not move');
  await guest.screenshot({ path: path.join(output, 'guest-driving.png') });
  await guest.keyboard.press('Escape');
  await guestFrame.locator('#pause').waitFor();
  const pausedTick = (await snapshot(guestFrame)).tick;
  await guestFrame.waitForFunction(
    (t) => JSON.parse(document.querySelector('#state').textContent).tick >= t + 20,
    pausedTick
  );
  await guestFrame.locator('#resume').click();
  assert.equal(await guestFrame.locator('#end').textContent(), 'Leave race');
  if (natural) {
    await guest.keyboard.press('Escape');
    await host.keyboard.press('Escape');
  } else {
    await host.keyboard.press('Escape');
    await hostFrame.locator('#end').click();
    await hostFrame.locator('#yes').click();
  }
  for (const page of frames) {
    if (natural) {
      await wait(
        page,
        () =>
          !document.querySelector('#complete').hidden || document.querySelector('#room-reason').textContent,
        360000
      );
      await page.locator('#complete').click();
    }
    await wait(
      page,
      () => !document.querySelector('#results').hidden || document.querySelector('#room-reason').textContent
    );
  }
  const route = await guest.evaluate(async () => {
    for (const peer of window.racePeers) {
      const stats = await peer.getStats();
      for (const transport of stats.values()) {
        if (!transport.selectedCandidatePairId) continue;
        const pair = stats.get(transport.selectedCandidatePairId);
        if (pair?.bytesSent > 0 && pair?.bytesReceived > 0)
          return [
            stats.get(pair.localCandidateId).candidateType,
            stats.get(pair.remoteCandidateId).candidateType,
          ];
      }
    }
  });
  assert(route, 'Both players must exchange data over a selected WebRTC route');
  if (relay) assert.deepEqual(route, ['relay', 'relay']);
  const final = await Promise.all(frames.map(snapshot));
  const rows = await Promise.all(frames.map((page) => page.locator('#results tbody tr').allTextContents()));
  const hashes = await Promise.all(
    frames.map((page) => page.locator('#results').getAttribute('data-room-digest'))
  );
  assert.equal(final[0].tick, final[1].tick);
  assert(final.every((s) => s.complete));
  assert.deepEqual(rows[0], rows[1]);
  assert.match(hashes[0], /^[a-f0-9]{64}$/);
  assert(hashes.every((h) => h === hashes[0]));
  assert(rows.every((r) => JSON.stringify(r) === JSON.stringify(rows[0])));
  if (natural) assert(!rows[0][0].includes('DNF'));
  await guest.screenshot({ path: path.join(output, 'guest-standings.png') });
  const capture = await host.evaluate(() => window.roomCapture);
  assert.equal(capture.commands.length, final[0].tick);
  assert(
    capture.commands.some((c) => c & 1 && c & 16),
    'Both drivers accelerated'
  );
  assert(
    capture.commands.some((c) => c & (1 << 17)),
    'Guest pause reached the host'
  );
  fs.writeFileSync(path.join(output, 'inputs.json'), JSON.stringify(capture));
  const { digest: headlessDigest, setup: admitted } = await host.evaluate(async () => {
    const replay = async ({ data }) => {
      try {
        const wasm = await import(data.module);
        await wasm.default();
        self.postMessage(JSON.parse(wasm.verify_room(data.grid, data.commands, data.early)));
      } catch (error) {
        self.postMessage({ error: String(error) });
      }
    };
    const script = new Blob(['self.onmessage = ' + replay.toString()], { type: 'text/javascript' });
    const url = URL.createObjectURL(script);
    const worker = new Worker(url, { type: 'module' });
    try {
      return await new Promise((resolve, reject) => {
        worker.onerror = (event) => reject(Error(event.message));
        worker.onmessage = ({ data }) => (data.error ? reject(Error(data.error)) : resolve(data));
        const { commands, early } = window.roomCapture;
        worker.postMessage(
          {
            module: new URL('wasm_spike.js', location.href).href,
            grid: window.roomGrid,
            commands: Uint32Array.from(commands),
            early,
          },
          [window.roomGrid.buffer]
        );
      });
    } finally {
      worker.terminate();
      URL.revokeObjectURL(url);
    }
  });
  assert.equal(admitted.track, four ? 'Aragon (Reverse)' : 'Aragon');
  assert.equal(admitted.reverse, four);
  if (four) assert.equal(admitted.kilometers, 1);
  assert.deepEqual(admitted.cars.slice(0, 2), ['Aeon Rally X', 'Viper']);
  assert.deepEqual(
    [
      admitted.fuel,
      admitted.tyres,
      admitted.damage,
      admitted.time,
      admitted.weather,
      admitted.slipstream,
      admitted.winner,
      admitted.fastest,
    ],
    [1, 3, 7, 960, 'showers', 'low', 18, 3]
  );
  assert.equal(headlessDigest, hashes[0], 'Renderer-free replay must match both browsers');
  if (series && !four)
    assert(
      capture.commands.some((c) => c & (1 << 22)),
      'AI open seats must drive'
    );
  for (const frame of frames) await frame.locator('#back').click();
  if (series) {
    for (const page of pages)
      await wait(
        page,
        () =>
          document
            .querySelector('#room-game')
            ?.contentDocument?.querySelector('#brief-track')
            ?.textContent.includes('Mandalika') || document.querySelector('#room-reason').textContent
      );
    const second = await Promise.all(
      pages.map(async (page) => (await page.locator('#room-game').elementHandle()).contentFrame())
    );
    await second[0].locator('#release').click();
    await second[0].waitForFunction(() => JSON.parse(document.querySelector('#state').textContent).tick > 4);
    await host.keyboard.press('Escape');
    await second[0].locator('#end').click();
    await second[0].locator('#yes').click();
    for (const frame of second) {
      await frame.locator('#results').waitFor();
      assert.match(await frame.locator('#series-score').textContent(), /Series standings/);
      await frame.locator('#back').click();
    }
  }
  await host.locator('#lobby-edit:enabled').waitFor();
  await guest.locator('#lobby-ready:enabled').waitFor();
  assert.equal(await host.locator('#lobby-start').isDisabled(), true);
  await host.locator('#lobby-leave').click();
  await host.locator('#open-room').click();
  assert.match(await host.locator('#host-course').textContent(), /Aragon/);
  assert.match(await host.locator('#host-rules').textContent(), /Aeon Cars/);
  await guest.locator('#room-closed').waitFor();
  assert.match(await guest.locator('#room-reason').textContent(), /other player left/);
  assert.deepEqual(errors, []);
  const result = {
    initial,
    driving,
    final,
    rows: rows[0],
    digest: hashes[0],
    headlessDigest,
    admitted,
    players: pages.length,
    series,
    natural,
    listed,
    route,
  };
  fs.writeFileSync(path.join(output, 'result.json'), JSON.stringify(result, null, 2));
  console.log('Confirmed ' + pages.length + '-player race', final[0].tick, route, rows[0]);
})()
  .catch((e) => {
    console.error(e);
    process.exitCode = 1;
  })
  .finally(async () => {
    for (const browser of browsers) await browser.close();
    console.log('Artifacts:', output);
  });
