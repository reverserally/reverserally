// Exercise real GR2 lap writes, then restore a save in a fresh browser profile.
// Node 22.13+ supplies node:sqlite for inspecting the downloaded rr.sqlite.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { DatabaseSync } = require('node:sqlite');
const { chromium } = require(path.resolve('.tools/wasm-browser/node_modules/playwright'));
const url = process.argv[2] || 'http://127.0.0.1:8080/';
fs.mkdirSync('output', { recursive: true });
const output = fs.mkdtempSync('output/wasm-save-');
async function setup(page) {
  await page.goto(url);
  await page.getByRole('button', { name: 'Race', exact: true }).click();
  await page.locator('#setup [aria-label=Aragon]').click();
  await page.locator('#match').click();
  while (Number(await page.locator('#opponents').inputValue()) > 1) {
    await page.locator('#ai-rows button[aria-label^="Remove"]').last().click();
  }
  await page.locator('#laps').fill('2');
  await page.locator('[data-tab=rules]').click();
  await page.locator('#weather').selectOption('fixed');
  await page.locator('#preset').selectOption('clear');
  await page.locator('[data-tab=cars]').click();
}
async function briefing(page) {
  await page.locator('#start').click();
  await page.waitForFunction(
    () => document.querySelector('#error').textContent || !document.querySelector('#briefing').hidden,
    null,
    { timeout: 600000 }
  );
  assert.equal(await page.locator('#error').textContent(), '');
}
async function snapshot(page, name) {
  const bytes = await page.evaluate(async () =>
    Array.from(await (await import('./save.js')).saveRequest('export'))
  );
  const file = path.join(output, name);
  fs.writeFileSync(file, Buffer.from(bytes));
  return file;
}
async function run() {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
  try {
    const first = await browser.newPage({ viewport: { width: 1280, height: 800 } });
    await setup(first);
    await first.locator('#skill-mode').selectOption('profiles');
    await briefing(first);
    assert.match(await first.locator('#track-record').textContent(), /No record yet/);
    await first.locator('#release').click();
    // waitForFunction treats a pending promise as truthy, so poll from Node.
    const deadline = Date.now() + 360000;
    for (;;) {
      const done = await first.evaluate(async () => {
        const catalog = await (await fetch('catalog.json')).json();
        const course = catalog.tracks.find((t) => t.name === 'Aragon').course;
        const { saveRequest } = await import('./save.js');
        const records = await saveRequest('records', [course, false]);
        return !!records.slots[0] || !!document.querySelector('#error').textContent;
      });
      if (done) break;
      assert(Date.now() < deadline, 'No GR2 record saved');
      await first.waitForTimeout(2000);
    }
    assert.equal(await first.locator('#error').textContent(), '');
    // Abrupt reload after the finish crossing tests durability before results.
    await first.reload();
    await first.getByRole('button', { name: 'Race', exact: true }).click();
    await first.locator('#track-details').click();
    await first.locator('#course-records li').first().waitFor();
    await first.waitForFunction(() => document.querySelector('#course-records img')?.naturalWidth > 0);
    await first.screenshot({ path: path.join(output, 'records.png') });
    const text = await first.locator('#course-records li').first().textContent();
    assert.match(text, /AI 1/);
    await first.locator('#track-info [data-page=setup]').click();
    await first.locator('#setup [data-page=home]').click();
    await first.locator('[data-page=options]').click();
    await first.locator('[data-category=local-save]').click();
    const [download] = await Promise.all([
      first.waitForEvent('download'),
      first.locator('#download-save').click(),
    ]);
    const exported = path.join(output, 'rr.sqlite');
    await download.saveAs(exported);
    await first.context().close();

    // Supply a known human pace by copying the driven full lap twice into the
    // disposable backup. Keep the live record and its original profile intact.
    const fixture = path.join(output, 'human-pace.sqlite');
    fs.copyFileSync(exported, fixture);
    const db = new DatabaseSync(fixture);
    const profile = db.prepare('SELECT id FROM browser_profile').get().id;
    const lap = db
      .prepare("SELECT * FROM laps WHERE controller='ai' AND first_lap=0 ORDER BY lap_ticks LIMIT 1")
      .get();
    assert(lap && lap.tyre_grip > 0 && JSON.parse(lap.sector_ticks).length);
    const race = JSON.parse(
      db.prepare('SELECT context_json FROM sessions WHERE id=?').get(lap.session_id).context_json
    );
    assert.equal(race.physics.roster[0].profile_id, profile);
    const { id, ...row } = lap;
    Object.assign(row, {
      participant_id: race.physics.roster[0].id,
      profile_id: profile,
      controller: 'human',
      driver_name: 'Player',
      ai_skill: null,
      effective_skill: null,
      peak_skill: null,
    });
    const insert = db.prepare(
      'INSERT INTO laps(' +
        Object.keys(row).join(',') +
        ') VALUES (' +
        Object.keys(row)
          .map(() => '?')
          .join(',') +
        ')'
    );
    for (const number of [2, 3]) {
      row.lap_number = number;
      insert.run(...Object.values(row));
    }
    db.close();

    const restored = await browser.newPage({ viewport: { width: 1280, height: 800 } });
    await restored.goto(url);
    await restored.locator('[data-page=options]').click();
    await restored.locator('[data-category=local-save]').click();
    restored.once('dialog', (dialog) => dialog.accept());
    await restored.locator('#save-file').setInputFiles(fixture);
    await restored.waitForFunction(
      () =>
        document.querySelector('#notice').textContent.includes('restored') ||
        document.querySelector('#error').textContent
    );
    assert.equal(await restored.locator('#error').textContent(), '');
    await assert.rejects(
      restored.evaluate(async () => (await import('./save.js')).saveRequest('restore', new Uint8Array(128))),
      /./
    );
    await setup(restored);
    assert.equal(await restored.locator('#skill-mode').inputValue(), 'auto');
    await restored.screenshot({ path: path.join(output, 'dynamic.png') });
    await briefing(restored);
    assert.match(await restored.locator('#track-record').textContent(), /AI 1/);
    await restored.waitForFunction(() => document.querySelector('#track-record img')?.naturalWidth > 0);
    await restored.screenshot({ path: path.join(output, 'briefing.png') });
    const saved = new DatabaseSync(await snapshot(restored, 'adaptive.sqlite'), { readOnly: true });
    const sessions = saved
      .prepare("SELECT context_json FROM sessions WHERE mode='race' ORDER BY started_unix_ms DESC")
      .all();
    const assignment = JSON.parse(sessions[0].context_json).physics.ai_skill_assignment;
    const evidence = assignment.adaptive.resolution;
    assert.equal(evidence.target, profile);
    assert.equal(evidence.source, 'track');
    assert.equal(evidence.pair_sessions, 1);
    assert(evidence.reference > 0);
    assert.equal(
      saved
        .prepare(
          "SELECT count(*) n FROM sessions WHERE mode='calibration' AND json_extract(context_json,'$.probe.kind')='dry'"
        )
        .get().n,
      1
    );
    saved.close();
    console.log('GR2 record, save restore and Auto baseline verified', text, assignment.baseline, output);
  } finally {
    await browser.close();
  }
}
run().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
