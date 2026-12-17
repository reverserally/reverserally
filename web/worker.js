import { bytes, prepareRace } from './admission.js';
import { raceBindings } from './wasm-runtime.js';

// Admission can decode a full GR2 map. Keep it off the menu thread.
const packs = new Map();
let paletteReady;
self.onmessage = async ({ data }) => {
  if (data.preview) {
    try {
      const { mount, preview_car, preview_record } = await raceBindings();
      const path = 'assets/palettes/RR/ReverseRally.pal';
      paletteReady ??= bytes(path).then((raw) => mount('/' + path, raw));
      await paletteReady;
      if (!data.record && !packs.has(data.path)) packs.set(data.path, bytes(data.path));
      const pixels = data.record
        ? preview_record(JSON.stringify(data.record))
        : preview_car(await packs.get(data.path), data.index, data.slot, data.hd, data.textures);
      const canvas = new OffscreenCanvas(256, 256);
      canvas.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(pixels), 256, 256), 0, 0);
      self.postMessage({ preview: data.preview, image: await canvas.convertToBlob() });
    } catch (error) {
      packs.delete(data.path);
      paletteReady = null;
      self.postMessage({ preview: data.preview, error: error.message || String(error) });
    }
    return;
  }
  try {
    const result = await prepareRace(data);
    self.postMessage(result, [result.bytes.buffer]);
  } catch (error) {
    self.postMessage({ error: error.message || String(error) });
  }
};
