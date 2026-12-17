import { initSync, work_on_forecast, forecast_worker_stopped } from './wasm_parallel.js';

self.onmessage = ({ data: { module, memory, signal } }) => {
  let instance;
  try {
    instance = initSync({ module, memory });
    self.postMessage('ready');
    let seen = 0;
    for (;;) {
      const epoch = Atomics.load(signal, 0);
      if (Atomics.load(signal, 1)) break;
      if (epoch === seen) {
        Atomics.wait(signal, 0, seen);
        continue;
      }
      seen = epoch;
      work_on_forecast();
    }
  } catch (error) {
    // The race thread may be spinning to join a forecast this worker claimed.
    // It cannot receive the message below until it returns.
    if (instance) forecast_worker_stopped();
    self.postMessage({ error: String(error) });
  } finally {
    instance?.__wbindgen_thread_destroy();
    self.close();
  }
};
