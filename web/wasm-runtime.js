// Each realm initializes its own instance. Only the live race explicitly shares
// its memory and compiled module with the forecast workers.
let bindings;
export function raceBindings() {
  return (bindings ??= load());
}
async function load() {
  if (globalThis.crossOriginIsolated && typeof SharedArrayBuffer === 'function' && navigator.hardwareConcurrency > 1) {
    try {
      const wasm = await import('./wasm_parallel.js');
      await wasm.default();
      return wasm;
    } catch (error) {
      console.warn('Parallel race runtime unavailable; using the serial planner.', error);
    }
  }
  const wasm = await import('./wasm_spike.js');
  await wasm.default();
  return wasm;
}

let poolReady;
export function startForecastWorkers(wasm) {
  if (wasm.enable_forecast_workers) return (poolReady ??= startPool(wasm));
}
async function startPool(wasm) {
  const { memory } = await wasm.default();
  const module = wasm.forecast_module();
  // Epoch and shutdown flag. A worker that's busy when several ticks finish
  // takes the latest job when it returns, without waiting for a window event.
  const signal = new Int32Array(new SharedArrayBuffer(2 * Int32Array.BYTES_PER_ELEMENT));
  const count = Math.min(5, navigator.hardwareConcurrency - 1);
  let finish;
  const initialized = new Promise(resolve => { finish = resolve; });
  let ready = 0;
  let stopped = false;
  globalThis.wakeForecastWorkers = () => {
    Atomics.add(signal, 0, 1);
    Atomics.notify(signal, 0);
  };
  function stop(error) {
    if (stopped) return;
    stopped = true;
    wasm.enable_forecast_workers(false);
    Atomics.store(signal, 1, 1);
    globalThis.wakeForecastWorkers();
    console.warn('Forecast workers unavailable; using the serial planner.', error);
    finish();
  }
  try {
    for (let i = 0; i < count; ++i) {
      const worker = new Worker(new URL('./forecast-worker.js', import.meta.url),
        { type: 'module', name: 'GR2 forecast ' + (i + 1) });
      worker.onerror = (event) => { event.preventDefault(); stop(event.message); };
      worker.onmessageerror = () => stop('Unreadable worker message');
      worker.onmessage = ({ data }) => {
        if (stopped) return;
        if (data === 'ready') {
          if (++ready === count) {
            wasm.enable_forecast_workers(true);
            finish();
          }
        } else stop(data.error);
      };
      try {
        worker.postMessage({ module, memory, signal });
      } catch (error) {
        worker.terminate(); // Initialization never reached this worker.
        throw error;
      }
    }
  } catch (error) { stop(error); }
  await initialized;
}
