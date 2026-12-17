import { initPickers, showThumb } from './pickers.js';
import { bindSave, closeLocalRace, saveRequest } from './save.js';
import { bindRace } from './race.js';
import { RaceSound } from './sound.js';
import { RaceRoom } from './rooms.js';
import { RoomRace } from './room-race.js';
import { roundOptions } from './room-setup.js';
import { raceBindings, startForecastWorkers } from './wasm-runtime.js';

import {
  applyRules,
  buildSetup,
  defaultRules,
  driverRow,
  readRules,
  rollPackCars,
  syncRules,
  trackChoices,
} from './setup-view.js';

buildSetup(false);
buildSetup(true);
const el = (id) => document.getElementById(id);
const query = new URLSearchParams(location.search);
const verify = query.has('verify');
const storageKey = 'reverserally.web.settings.v1';
const volumeNames = {
  volume: 'Master',
  engine_volume: 'Engine',
  ai_volume: 'AI cars',
  skid_volume: 'Tyres',
  effects_volume: 'Effects',
  rain_volume: 'Rain',
};
let catalog, defaults, wasm, sound, room;
let playing = false;
let loading = false;
let openPicker,
  aiCars = [],
  aiSkills = [],
  aiPaces = [],
  aiAggressions = [];
let saveSelections,
  driverPage = 0;

async function fetchFile(path) {
  const response = await fetch(path);
  if (!response.ok) throw Error(path + ' (HTTP ' + response.status + ')');
  return response;
}

function savedOptions() {
  try {
    const saved = JSON.parse(localStorage.getItem(storageKey));
    return saved && typeof saved === 'object' ? saved : {};
  } catch {
    el('notice').textContent = 'Saved settings could not be read. Using the defaults.';
    return {};
  }
}

function carId(car) {
  return car.path + '#' + car.index;
}
function selectedCar(slot) {
  const id = slot ? aiCars[slot - 1] || el('opponentCar').value : el('car').value;
  return catalog.cars.find((car) => carId(car) === id);
}
function selectedTrack() {
  return catalog.tracks.find((track) => track.path === el('track').value);
}

function updateDrivers() {
  if (el('setup').hidden) return;
  const track = selectedTrack(),
    limit = el('extended').getAttribute('aria-pressed') === 'true' ? 24 : track?.grid_slots || 1;
  const opponents = el('opponents');
  opponents.max = limit - 1;

  const count = opponents.valueAsNumber + 1,
    page = el('setup');
  page.querySelector('.drivers h2').textContent = 'Drivers (' + count + '/' + limit + ')';
  el('add-ai').disabled = count >= limit;
  el('match').disabled = count < 2;
  const player = selectedCar(0);
  el('match-pack').disabled = count < 2 || !player || Boolean(player.error);
  trackChoices(page, catalog, track ? [catalog.tracks.indexOf(track)] : [], (i) => {
    el('track').value = catalog.tracks[i].path;
    updateDrivers();
    saveSelections();
  });
  function rating(label, value, min, max, change) {
    const group = document.createElement('span'),
      input = document.createElement('input');
    group.className = 'driver-rating';
    Object.assign(input, { type: 'number', min, max, value, required: true });
    input.setAttribute('aria-label', label);
    input.oninput = () => {
      if (input.checkValidity()) change(input.valueAsNumber);
    };
    for (const delta of [-1, 1]) {
      const b = document.createElement('button');
      b.type = 'button';
      b.setAttribute('aria-label', (delta < 0 ? 'Decrease ' : 'Increase ') + label);
      b.textContent = delta < 0 ? '-' : '+';
      b.onclick = () => {
        if (delta < 0) input.stepDown();
        else input.stepUp();
        input.dispatchEvent(new Event('input', { bubbles: true }));
      };
      if (delta > 0) group.append(input);
      group.append(b);
    }
    return group;
  }
  const dynamic = el('skill-mode').value !== 'profiles';
  page.querySelector('.driver-head span:nth-child(3)').textContent = dynamic ? 'Pace' : 'Skill';
  const pages = Math.ceil(count / 12);
  driverPage = Math.min(driverPage, pages - 1);
  const pager = page.querySelector('.driver-actions .page-indicator');
  pager.hidden = pages <= 1;
  pager.querySelector('small').textContent = driverPage + 1 + '/' + pages;
  pager.querySelectorAll('button').forEach((button, i) => {
    button.disabled = i ? driverPage + 1 >= pages : driverPage === 0;
    button.onclick = () => {
      driverPage += i ? 1 : -1;
      updateDrivers();
    };
  });
  const rows = Array.from({ length: Math.min(count - 12 * driverPage, 12) }, (_, rowIndex) => {
    const slot = rowIndex + 12 * driverPage;
    const i = slot - 1;
    const car = selectedCar(slot),
      name = slot ? 'A' + String(slot + 1).padStart(2, '0') : 'PLY';
    const remove = slot
      ? () => {
          for (const entries of [aiCars, aiSkills, aiPaces, aiAggressions]) entries.splice(i, 1);
          opponents.valueAsNumber--;
          updateDrivers();
          saveSelections();
        }
      : null;
    const fields = slot
      ? [
          dynamic ? rating(name + ' pace', aiPaces[i] ?? 5, 1, 10, (v) => (aiPaces[i] = v)) : rating(name + ' skill', aiSkills[i] ?? el('skill').valueAsNumber, 0, 200, (v) => (aiSkills[i] = v)),
          rating(name + ' aggression', aiAggressions[i] ?? 5, 1, 10, (v) => (aiAggressions[i] = v)),
        ]
      : [document.createElement('span'), document.createElement('span')];
    const row = driverRow(name, car, slot, () => openPicker(slot, car || catalog.cars[0]), remove, fields);
    if (car) showThumb(row.querySelector('img'), car, slot);
    return row;
  });
  el('ai-rows').replaceChildren(...rows);
}

function showPage(id) {
  for (const page of document.querySelectorAll('.page')) page.hidden = page.id !== id;
  if (id === 'home' && playing) {
    el('menu').hidden = true;
    el('menu').inert = true;
    el('viewport').inert = false;
    el('resume').focus();
    return;
  }
  if (id === 'setup') updateDrivers();
  el('restore-save').disabled = playing;
  if (id === 'options' && !playing) document.querySelector('[data-category=graphics]').hidden = false;
  const first =
    el(id).querySelector('[id]:not([hidden]) > .format .mode') ||
    el(id).querySelector('button:not([disabled])');
  first?.focus({ preventScroll: true });
}
function selectTab(key, current, selector) {
  for (const button of document.querySelectorAll(selector)) {
    const id = button.dataset[key];
    button.setAttribute('aria-pressed', String(id === current));
    el(id).hidden = id !== current;
  }
}
function scaleUi() {
  document.documentElement.style.setProperty('--scale', Math.min(innerWidth / 1100, innerHeight / 800));
  document.documentElement.style.setProperty('--pause-scale', Math.min(innerWidth / 1280, innerHeight / 734));
}
scaleUi();
window.addEventListener('resize', scaleUi);

function addCars(id) {
  const groups = new Map();
  for (const car of catalog.cars) {
    if (!groups.has(car.group)) {
      const group = document.createElement('optgroup');
      group.label = car.group;
      el(id).append(group);
      groups.set(car.group, group);
    }
    groups.get(car.group).append(new Option(car.name, carId(car)));
  }
}

// Desktop options use a value between two step buttons. Keep the input as
// the source of truth for keyboard access, validation and browser storage.
function optionRows() {
  for (const label of document.querySelectorAll('#options label')) {
    const control = label.querySelector('input, select');
    const fieldName = label.firstChild.textContent.trim();
    const group = document.createElement('span');
    group.className = 'stepper';
    const step = (direction) => {
      if (control.type === 'checkbox') control.checked = !control.checked;
      else if (control.tagName === 'SELECT') {
        control.selectedIndex =
          (control.selectedIndex + direction + control.options.length) % control.options.length;
      } else if (direction > 0) control.stepUp();
      else control.stepDown();
      control.dispatchEvent(new Event('input', { bubbles: true }));
      control.dispatchEvent(new Event('change', { bubbles: true }));
    };
    function button(text, name, click) {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = text;
      b.setAttribute('aria-label', name);
      b.onclick = (event) => {
        event.preventDefault();
        click();
      };
      return b;
    }
    group.append(button('-', 'Decrease ' + fieldName, () => step(-1)));
    if (control.type === 'checkbox' || control.tagName === 'SELECT') {
      const value = button('', fieldName, () => step(1));
      value.className = 'setting-value';
      const sync = () => {
        value.textContent =
          control.type === 'checkbox'
            ? control.checked
              ? 'On'
              : 'Off'
            : control.selectedOptions[0]?.textContent;
      };
      control.hidden = true;
      group.append(control, value);
      sync();
      control.addEventListener('input', sync);
      control.addEventListener('change', sync);
    } else {
      group.append(control);
      const output = label.querySelector('output');
      if (output) group.append(output);
    }
    group.append(button('+', 'Increase ' + fieldName, () => step(1)));
    label.append(group);
  }
}

function initializeForm() {
  el('textures').closest('label').hidden = !catalog.hd_car_textures;
  for (const track of catalog.tracks) el('track').add(new Option(track.name, track.path));
  addCars('car');
  addCars('opponentCar');
  for (const [key, title] of Object.entries(volumeNames)) {
    const label = document.createElement('label'),
      slider = document.createElement('input'),
      output = document.createElement('output');
    slider.id = key;
    slider.type = 'range';
    slider.min = 0;
    slider.max = 100;
    output.htmlFor = key;
    output.id = key + '-value';
    label.append(title, slider, output);
    el('volumes').append(label);
  }
  const firstCar = carId(catalog.cars.find((c) => c.group === 'ReverseRally') || catalog.cars[0]);
  const { useTrackWeather, rolling, ...raceDefaults } = defaultRules(defaults);
  const initial = {
    track: catalog.tracks[0].path,
    car: firstCar,
    opponentCar: firstCar,
    opponents: 3,
    skill: 90,
    'skill-mode': 'auto',
    challenge: defaults.game.ai_challenge,
    adjustment: defaults.game.ai_race_adjustment,
    range: defaults.game.ai_dynamic_range,
    'catch-up': defaults.game.ai_catch_up,
    consistency: 'profiles',
    aggression: 'profiles',
    randomness: String(defaults.game.ai_skill_randomisation),
    distance: defaults.game.race_distance,
    ...raceDefaults,
    trackWeather: useTrackWeather ? 'on' : 'off',
    rolling: rolling ? 'on' : 'off',
    laps: defaults.game.race_laps,
    reverse: defaults.game.reverse_track,
    hd: defaults.graphics.hd_cars,
    textures: defaults.graphics.hd_car_textures,
    hud: defaults.effects.hud,
    'hud-style': defaults.effects.hud_style,
    fps: defaults.graphics.show_fps,
    ...Object.fromEntries(Object.keys(volumeNames).map((k) => [k, defaults.sound[k]])),
  };
  const saved = savedOptions();
  if (saved.skill !== undefined && saved['skill-mode'] === undefined) saved['skill-mode'] = 'profiles';
  el('extended').setAttribute('aria-pressed', String(saved.extended === true));
  const savedRatings = (values, min, max) =>
    Array.isArray(values)
      ? values.slice(0, 23).map((v) => (Number.isInteger(v) && v >= min && v <= max ? v : null))
      : [];
  aiPaces = savedRatings(saved.aiPaces, 1, 10);
  aiSkills = savedRatings(saved.aiSkills, 0, 200);
  aiAggressions = savedRatings(saved.aiAggressions, 1, 10);
  if (typeof saved.fps === 'boolean') saved.fps = saved.fps ? 'number' : 'off';
  aiCars = Array.isArray(saved.aiCars)
    ? saved.aiCars.slice(0, 23).map((v) => (typeof v === 'string' ? v : null))
    : [];
  for (const [id, defaultValue] of Object.entries(initial)) {
    const input = el(id);
    const value = saved[id];
    if (input.type === 'checkbox') input.checked = typeof value === 'boolean' ? value : defaultValue;
    else if (typeof defaultValue === 'number') {
      input.value =
        Number.isFinite(value) && value >= +input.min && value <= +input.max ? value : defaultValue;
      if (!input.checkValidity()) input.value = defaultValue;
    } else if ([...input.options].some((option) => option.value === value)) {
      input.value = value;
    } else if (typeof value === 'string' && ['track', 'car', 'opponentCar'].includes(id)) {
      const missing = new Option('Unavailable: ' + value, value, false, true);
      missing.disabled = true;
      input.add(missing);
    } else {
      input.value = defaultValue;
    }
  }
  const update = () => {
    const values = {
      aiCars,
      aiSkills,
      aiPaces,
      aiAggressions,
      extended: el('extended').getAttribute('aria-pressed') === 'true',
    };
    for (const key of Object.keys(initial)) {
      const input = el(key);
      if (!input.checkValidity()) return;
      values[key] =
        input.type === 'checkbox'
          ? input.checked
          : typeof initial[key] === 'number'
            ? input.valueAsNumber
            : input.value;
    }
    if (playing) {
      for (const key of Object.keys(volumeNames)) sound.settings[key] = el(key).valueAsNumber;
      wasm.set_display(el('hud').checked, el('fps').value, el('hud-style').value);
    }
    try {
      localStorage.setItem(storageKey, JSON.stringify(values));
    } catch {
      el('notice').textContent = 'Browser storage is unavailable. Settings apply for this visit.';
    }
  };
  for (const key of Object.keys(volumeNames)) {
    const show = () => {
      el(key + '-value').value = el(key).value + '%';
    };
    show();
    el(key).addEventListener('input', show);
  }
  openPicker = initPickers(catalog, showPage, (slot, car) => {
    if (slot) aiCars[slot - 1] = carId(car);
    else el('car').value = carId(car);
    updateDrivers();
    update();
  });
  saveSelections = update;
  el('extended').onclick = () => {
    const enabling = el('extended').getAttribute('aria-pressed') !== 'true';
    el('extended').setAttribute('aria-pressed', String(enabling));
    updateDrivers();
    update();
  };
  el('add-ai').onclick = () => {
    el('opponents').stepUp();
    driverPage = Math.floor(el('opponents').valueAsNumber / 12);
    updateDrivers();
    update();
  };
  const syncSkill = () => {
    const mode = el('skill-mode').value;
    for (const [id,enabled] of [['skill',mode === 'profiles'],['challenge',mode === 'auto'],
        ['adjustment',mode === 'auto'],['range',mode !== 'profiles']]) {
      const field = el(id).closest('.race-field');
      if (id === 'skill' || id === 'challenge') field.hidden = id === 'skill' ? mode !== 'profiles' : mode === 'profiles';
      for (const control of field.querySelectorAll('button,input,select')) control.disabled = !enabled;
    }
    updateDrivers();
  };
  syncSkill();
  el('skill-mode').addEventListener('input', syncSkill);
  bindSave();
  el('skill').addEventListener('input', () => {
    if (el('skill').checkValidity()) {
      aiSkills = [];
      updateDrivers();
    }
  });
  syncRules(el('setup'), '');
  el('menu').addEventListener('input', (event) => {
    if (event.target.closest('#setup, #options')) update();
  });
  for (const button of document.querySelectorAll('[data-page]'))
    button.onclick = () => showPage(button.dataset.page);
  for (const button of document.querySelectorAll('[data-tab]'))
    button.onclick = () => selectTab('tab', button.dataset.tab, '[data-tab]');
  for (const button of document.querySelectorAll('[data-category]'))
    button.onclick = () => selectTab('category', button.dataset.category, '[data-category]');
  for (const button of document.querySelectorAll('[data-step]'))
    button.onclick = () => {
      const input = el(button.dataset.step);
      if (button.value === '1') input.stepUp();
      else input.stepDown();
      input.dispatchEvent(new Event('input', { bubbles: true }));
    };
  el('match').onclick = () => {
    aiCars = [];
    el('opponentCar').value = el('car').value;
    updateDrivers();
    update();
  };
  el('match-pack').onclick = () => {
    const count = el('opponents').valueAsNumber + 1;
    const [player, ...opponents] = rollPackCars(catalog.cars, selectedCar(0), count).map(carId);
    el('car').value = player;
    aiCars = opponents;
    updateDrivers();
    update();
  };
  optionRows();
  selectTab('category', 'graphics', '[data-category]');
  el('build').textContent = 'Build ' + catalog.build;
  showPage(verify || location.hash === '#race' ? 'setup' : 'home');
  if (location.hash === '#race') history.replaceState(null, '', location.pathname + location.search);
  window.addEventListener('keydown', (event) => {
    if ((playing && el('menu').hidden) || loading || !['Escape', 'ArrowDown', 'ArrowUp'].includes(event.key))
      return;
    if (event.key === 'Escape') {
      if (document.querySelector('dialog[open]')) return;
      if (!el('car-picker').hidden) el('pick-cancel').click();
      else if (!el('room-editor').hidden) el('room-cancel').click();
      else if (!el('room').hidden || !el('lobby').hidden) room.leave();
      else showPage(!el('track-info').hidden ? 'setup' : 'home');
      return;
    }
    if (!el('home').hidden) {
      const buttons = Array.from(el('home').querySelectorAll('button'));
      const i = buttons.indexOf(document.activeElement);
      buttons[(i + (event.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length].focus();
      event.preventDefault();
    }
  });
}

function selection() {
  const settings = structuredClone(defaults);
  settings.game.race_distance = el('distance').value;
  settings.game['race_' + settings.game.race_distance] = el('laps').valueAsNumber;
  applyRules(settings, readRules(''));
  settings.game.reverse_track = el('reverse').checked;
  const mode = el('skill-mode').value;
  settings.game.ai_skill_mode = mode === 'profiles' ? 'fixed' : 'dynamic';
  settings.game.ai_dynamic_baseline_mode = mode === 'auto' ? 'auto' : 'manual';
  if (mode !== 'profiles' && mode !== 'auto') settings.game.ai_dynamic_baseline = Number(mode);
  settings.game.ai_dynamic_range = el('range').value;
  settings.game.ai_challenge = el('challenge').value;
  settings.game.ai_race_adjustment = el('adjustment').value;
  settings.game.extended_starting_grid = el('extended').getAttribute('aria-pressed') === 'true';
  settings.game.ai_catch_up = el('catch-up').value;
  settings.game.ai_consistency_override =
    el('consistency').value === 'profiles' ? null : Number(el('consistency').value);
  settings.game.ai_aggression_override =
    el('aggression').value === 'profiles' ? null : Number(el('aggression').value);
  settings.game.ai_skill_randomisation = Number(el('randomness').value);
  settings.graphics.hd_cars = el('hd').checked;
  settings.graphics.hd_car_textures = el('textures').checked;
  for (const key of Object.keys(volumeNames)) settings.sound[key] = el(key).valueAsNumber;
  const roster = Array.from({ length: el('opponents').valueAsNumber + 1 }, (_, slot) => {
    const car = selectedCar(slot);
    return {
      car: car.path,
      car_index: car.index,
      name: slot ? 'AI ' + slot : 'Player',
      controller: slot ? 'ai' : 'human',
      ...(slot
        ? { pace: aiPaces[slot - 1] ?? 5, skill: aiSkills[slot - 1] ?? el('skill').valueAsNumber, aggression: aiAggressions[slot - 1] ?? 5 }
        : {}),
    };
  });
  return {
    track: selectedTrack().path,
    roster,
    settings,
    palette: 'assets/palettes/RR/ReverseRally.pal',
  };
}

function prepare(race) {
  if (!race.room) {
    navigator.storage?.persist?.().catch(() => {});
    return saveRequest('prepare',race).then(result => {
      if (result.saveWarning) el('notice').textContent = result.saveWarning;
      return result;
    });
  }
  return new Promise((resolve, reject) => {
    const worker = new Worker(new URL('./worker.js', import.meta.url), { type: 'module' });
    worker.onmessage = ({ data }) => {
      worker.terminate();
      if (data.error) reject(Error(data.error));
      else resolve(data);
    };
    worker.onerror = (event) => {
      worker.terminate();
      reject(Error(event.message));
    };
    worker.postMessage(race);
  });
}

function fail(error) {
  el('error').textContent = error?.message || String(error);
  el('status').textContent = '';
}

function unlockAudio() {
  if (!sound)
    sound = new RaceSound(
      Object.fromEntries(Object.keys(volumeNames).map((key) => [key, el(key).valueAsNumber]))
    );
  return sound.unlock().catch((error) => {
    el('notice').textContent = 'Audio unavailable. ' + error.message;
  });
}

async function launchMultiplayer({ setup, round, members, slot, grid, seed }) {
  const { track, settings, roster } = roundOptions(catalog, defaults, setup, round, members, grid);
  if (track.gr2 && setup.cars.some((_, i) => !members.includes(i))) await startForecastWorkers(wasm);
  const role = slot + 1;
  el('loading-track').textContent = track.name;
  el('loading').hidden = false;
  el('menu').inert = true;
  const { bytes, digest } = await prepare({
    room: true,
    seed,
    track: track.path,
    palette: 'assets/palettes/RR/ReverseRally.pal',
    settings,
    roster,
  });
  if (room.lobby.closed) return;
  window.addEventListener('race-grid-ready', () => room.loaded(digest), { once: true });
  window.presentRaceAudio = (...args) => sound.present(...args);
  el('menu').hidden = true;
  el('viewport').hidden = false;
  const graphics = {
    ...defaults.graphics,
    hd_cars: el('hd').checked,
    hd_car_textures: el('textures').checked,
  };
  wasm.launch(
    bytes,
    false,
    el('hud').checked,
    el('fps').value,
    el('hud-style').value,
    JSON.stringify(graphics),
    role
  );
  playing = true;
  el('game').focus();
}

async function load() {
  if (el('opponents').validity.rangeOverflow) {
    fail(Error('Reduce drivers or enable extended grid.'));
    return;
  }
  if (
    playing ||
    loading ||
    ![...el('grid').elements].every((input) => input.closest('dialog') || input.reportValidity())
  )
    return;
  if (
    !verify &&
    (!selectedTrack() ||
      !catalog.cars.some((c) => carId(c) === el('car').value) ||
      Array.from(
        { length: el('opponents').valueAsNumber },
        (_, i) => aiCars[i] || el('opponentCar').value
      ).some((id) => !catalog.cars.some((c) => carId(c) === id)))
  ) {
    fail(Error('A saved selection is missing. Choose an available track and car in Race setup.'));
    return;
  }
  loading = true;
  el('loading').querySelector('small').textContent = 'Loading';
  el('start').disabled = true;
  el('error').textContent = '';
  const race = verify ? { settings: structuredClone(defaults) } : selection();
  el('loading-track').textContent = verify ? 'Aragon' : selectedTrack().name;
  el('loading').hidden = false;
  el('menu').inert = true;
  el('grid').disabled = true;
  el('status').textContent = 'Preparing ' + (verify ? 'verification race' : selectedTrack().name) + '…';
  sound = new RaceSound(race.settings.sound);
  window.presentRaceAudio = (...args) => sound.present(...args);
  const audioReady = sound.unlock().catch((error) => {
    el('notice').textContent = 'Audio unavailable. ' + error.message;
  });
  try {
    // Only the GR2 planner forecasts. The verification fixture is a GR1 track.
    if (!verify && selectedTrack().gr2 && race.roster.some(driver => driver.controller === 'ai'))
      await startForecastWorkers(wasm);
    const [bytes] = await Promise.all([
      verify
        ? fetchFile('fixture.bin')
            .then((r) => r.arrayBuffer())
            .then((b) => new Uint8Array(b))
        : prepare(race).then((result) => result.bytes),
      audioReady,
    ]);
    el('menu').hidden = true;
    el('viewport').hidden = false;
    wasm.launch(
      bytes,
      verify,
      el('hud').checked,
      el('fps').value,
      el('hud-style').value,
      JSON.stringify(race.settings.graphics),
      0
    );
    playing = true;
    el('game').focus();
  } catch (error) {
    fail(error);
    el('loading').hidden = true;
    el('menu').hidden = false;
    el('viewport').hidden = true;
    el('menu').inert = false;
    el('grid').disabled = false;
    await closeLocalRace().catch(fail);
    await sound.context?.close();
  } finally {
    loading = false;
    el('start').disabled = false;
  }
}

bindRace({
  command(value) {
    if (value === 1) sound?.context?.resume().catch(() => {});
    el('game').focus();
    if (room?.role) room.command(value);
    else wasm.command(value);
  },
  options() {
    // Keep the canvas laid out while the settings cover the paused race.
    el('viewport').inert = true;
    el('menu').hidden = false;
    el('menu').inert = false;
    // Mesh choices take effect when a scene is prepared.
    document.querySelector('[data-category=graphics]').hidden = true;
    selectTab('category', 'display', '[data-category]');
    showPage('options');
  },
  async back() {
    if (room?.role) {
      room.lobby.continueRace();
      return;
    }
    if (!verify) {
      try { await closeLocalRace(); } catch (error) { fail(error); return; }
    }
    history.replaceState(null, '', '#race');
    location.reload();
  },
});
el('start').onclick = load;
window.addEventListener('blur', () => sound?.silence());
document.addEventListener('visibilitychange', () => {
  if (document.hidden) sound?.silence();
});
window.addEventListener('error', (event) => fail(event.error || event.message));
window.addEventListener('unhandledrejection', (event) => fail(event.reason));

try {
  if (query.has('renderer')) throw Error('Renderer selection has been removed. This build requires WebGPU.');
  [catalog, defaults] = await Promise.all(
    ['catalog.json', 'defaults.json'].map((path) => fetchFile(path).then((r) => r.json()))
  );
  initializeForm();
  if (!navigator.gpu)
    throw Error('WebGPU is unavailable. Use a WebGPU-capable browser on HTTPS or localhost.');
  if (!(await navigator.gpu.requestAdapter())) throw Error('No WebGPU adapter is available.');
  wasm = await raceBindings();
  if (location.hash === '#room-round' && parent !== window) {
    const config = parent.attachRoomRound(
      window,
      (lobby, slot, members) => (room = new RoomRace(lobby, slot, members))
    );
    const presentResults = window.presentRaceResults;
    window.presentRaceResults = (data, early) => {
      presentResults(data, early);
      if (data) el('series-score').textContent = room.lobby.finishScreen(JSON.parse(data).rows) || '';
    };
    try {
      sound = room.lobby.audio();
      await launchMultiplayer(config);
    } catch (error) {
      room.lobby.fail(error.message || String(error));
    }
  } else {
    room = new RaceRoom(catalog, defaults, showPage, unlockAudio, openPicker);
    room.audio = () => sound;
    el('open-room').disabled = false;
    if (room.joining && !verify) room.open();
  }
  el('grid').disabled = verify;
  el('start').disabled = false;
  el('status').textContent = verify ? 'Native comparison · Aragon' : '';
} catch (error) {
  fail(error);
}
