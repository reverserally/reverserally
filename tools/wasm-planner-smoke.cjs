// Compare complete worlds for the same eight-AI grid and fixed human inputs.
const assert = require('node:assert/strict');
const path = require('node:path');
const { chromium } = require(path.resolve('.tools/wasm-browser/node_modules/playwright'));

async function runGrid(browser, blockWorkers) {
  const page = await browser.newPage();
  try {
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    if (blockWorkers) await page.route('**/forecast-worker.js', route => route.abort());
    await page.addInitScript(() => {
      window.Worker = class extends Worker {
        constructor(url, options) {
          super(url, options);
          if (new URL(url, location.href).pathname.endsWith('/save-worker.js')) {
            this.addEventListener('message', ({ data }) => {
              if (data.result?.bytes) window.plannerGrid = data.result.bytes;
            });
          }
        }
      };
    });
    await page.goto(process.argv[2] || 'http://127.0.0.1:8080/');
    assert(await page.evaluate(() => crossOriginIsolated), 'Serve with tools/serve-web.py');
    await page.getByRole('button', { name: 'Race', exact: true }).click();
    await page.locator('#setup [aria-label="Aragon"]').click();
    await page.locator('#skill-mode').selectOption('profiles');
    await page.locator('#extended').click();
    while (Number(await page.locator('#opponents').inputValue()) < 8) await page.locator('#add-ai').click();
    await page.locator('#start').click();
    await page.locator('#release').waitFor({ timeout: 180000 });
    const result = await page.evaluate(async checkSerial => {
      const { raceBindings } = await import('./wasm-runtime.js');
      const live = await raceBindings();
      let expected;
      if (checkSerial) {
        const serial = await import('./wasm_spike.js');
        await serial.default();
        expected = serial.verify_solo(window.plannerGrid);
      }
      const before = live.forecast_results_used();
      const actual = live.verify_solo(window.plannerGrid);
      return { expected, actual, workerResults: live.forecast_results_used() - before };
    }, !blockWorkers);
    assert.deepEqual(errors, []);
    return result;
  } finally {
    await page.close();
  }
}

async function check() {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
  try {
    const parallel = await runGrid(browser, false);
    assert.match(parallel.expected, /^[0-9a-f]{64}$/);
    assert.equal(parallel.actual, parallel.expected, 'Parallel planning changed the world or race state');
    assert(parallel.workerResults > 0, 'No worker contributed to the final plans');
    const fallback = await runGrid(browser, true);
    assert.equal(fallback.actual, parallel.expected, 'Worker startup failure changed the result');
    assert.equal(fallback.workerResults, 0);
    console.log('Eight-AI planner parity', parallel);
  } finally {
    await browser.close();
  }
}
check().catch(error => { console.error(error); process.exitCode = 1; });
