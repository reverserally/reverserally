import { raceBindings } from './wasm-runtime.js';

export async function bytes(path) {
  const response = await fetch(path);
  if (!response.ok) throw Error(path + ' (HTTP ' + response.status + ')');
  return new Uint8Array(await response.arrayBuffer());
}

export async function prepareRace(data) {
  const { track, roster, settings, palette } = data;
  const { mount, prepare } = await raceBindings();
  const files = new Set([track, palette, ...roster.map((driver) => driver.car)]);
  await Promise.all(
    Array.from(files, async (path) => {
      mount('/' + path, await bytes(path));
    })
  );
  mount('/roster.json', new TextEncoder().encode(JSON.stringify(roster)));
  const options = {
    ...(data.room ? { network_controllers: true, weather_seed: data.seed } : {}),
    track: '/' + track,
    palette: '/' + palette,
    roster: '/roster.json',
    [settings.game.race_distance]: settings.game['race_' + settings.game.race_distance],
    reverse_track: settings.game.reverse_track,
    seed: settings.game.seed,
    ...(data.localSave ? { ai_probe: true } : {}),
    scenery_cache: 'off',
  };
  const prepared = prepare(JSON.stringify(options), JSON.stringify(settings));
  const hash = data.room ? await crypto.subtle.digest('SHA-256', prepared) : null;
  const digest =
    hash && Array.from(new Uint8Array(hash), (byte) => byte.toString(16).padStart(2, '0')).join('');
  return { bytes: prepared, digest };
}
