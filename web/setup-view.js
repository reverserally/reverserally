// Both browser race modes use the desktop race picker's 1100 x 770 logical canvas.
const el = (id) => document.getElementById(id);
const options = (entries) =>
  entries
    .map((entry) => {
      const [value, label] = Array.isArray(entry) ? entry : [entry, entry];
      return `<option value="${value}">${label}</option>`;
    })
    .join('');
export const consumables = [
  ['fuel_use', 'Fuel use', 0, 100],
  ['tyre_wear', 'Tyre wear', 0, 100],
  ['damage', 'Damage', 0, 100],
  ['car_collision_damage', 'Car damage', -1, 100],
  ['scenery_collision_damage', 'Scenery damage', -1, 100],
  ['fuel_mass', 'Fuel mass (kg)', 0, 200],
];
export const weatherPresets = {
  default: 'Default',
  clear: 'Clear',
  partly_cloudy: 'Partly cloudy',
  overcast: 'Overcast',
  foggy: 'Foggy',
  light_rain: 'Light rain',
  moderate_rain: 'Moderate rain',
  heavy_rain: 'Heavy rain',
  random: 'Random',
};
const num = (id, min, max, step = 1) =>
  `<input id="${id}" type="number" min="${min}" max="${max}" step="${step}" required>`;
const select = (id, entries) => `<select id="${id}">${options(entries)}</select>`;
const locked = (value, reason = 'Unavailable in browser races') =>
  `<input value="${value}" disabled title="${reason}">`;
function row(label, control) {
  control = control.replace(/<(select|input) /, '<$1 aria-label="' + label + '" ');
  const disabled = control.includes(' disabled') ? ' disabled' : '';
  return `<div class="race-field"><span>${label}</span><span class="race-value"><button type="button" data-nudge="-1" aria-label="Decrease ${label}"${disabled}>-</button>${control}<button type="button" data-nudge="1" aria-label="Increase ${label}"${disabled}>+</button></span></div>`;
}
const title = (s) => s[0].toUpperCase() + s.slice(1).replaceAll('_', ' ');
const choices = (a) => a.map((v) => [v, title(v)]);
const pageSizes =
  '<span class="page-indicator"><button disabled aria-label="Previous page">&lt;</button><small>1 / 1</small><button disabled aria-label="Next page">&gt;</button></span>';

export function rollPackCars(cars, source, count) {
  const pack = cars.filter((car) => car.path === source.path && !car.error);
  return Array.from({ length: count }, () => pack[Math.floor(Math.random() * pack.length)]);
}

export function buildSetup(room) {
  const page = el(room ? 'room-editor' : 'setup'),
    p = room ? 'room-' : '';
  const distanceId = room ? 'room-unit' : 'distance',
    cars = room ? 'room-cars-pane' : 'cars',
    rules = room ? 'room-rules-pane' : 'rules';
  page.classList.add('race-picker');
  const pick = (id, values) => select(p + id, values);
  const onOff = (key) =>
    `<select id="${p + key}"><option value="off">Off</option><option value="on">On</option></select>`;
  const pane = (cls, heading, body) =>
    `<section class="race-panel ${cls}"><h2>${heading}</h2>${body}</section>`;
  const conditions =
    row(
      'Starting time',
      pick('time', [
        ['track', 'Default'],
        ['480', 'Morning'],
        ['720', 'Noon'],
        ['960', 'Afternoon'],
        ['1080', 'Evening'],
        ['0', 'Night'],
      ])
    ) +
    row('Day/night cycle', num(p + 'dayCycle', 0, 60)) +
    row('Weather mode', pick('weather', choices(['fixed', 'scenario', 'random']))) +
    row('Weather', pick('preset', Object.entries(weatherPresets))) +
    row(
      'Forecast',
      pick('scenario', choices(['passing_rain', 'clearing', 'rain', 'showers', 'cloudy', 'random']))
    ) +
    row('Weather cycle', num(p + 'cycle', 0, 60)) +
    row('Weather variability', pick('variability', choices(['low', 'medium', 'high']))) +
    row('Use track weather', onOff('trackWeather')) +
    row('Rain chance', num(p + 'chance', 0, 100));
  const ai = (name, control, value) => row(name, !room && control ? control : locked(value));
  const skillModes = [
    ['profiles', 'Profiles'],
    ['auto', 'Auto'],
    ...Array.from({ length: 201 }, (_, skill) => [String(skill), 'Manual ' + skill]),
  ];
  const levels = choices(['none', 'low', 'medium', 'high']);
  const skillRows =
    ai('Skill', select('skill-mode', skillModes), 'Profiles') +
    (room ? '' : ai('Field skill', num('skill', 0, 200))) +
    ai('Challenge', select('challenge', choices(['relaxed', 'balanced', 'challenging'])), '-') +
    ai('In-race', select('adjustment', levels), '-') +
    ai('Range', select('range', levels), '-');
  const ratings = (min) => [
    ['profiles', 'Profiles'],
    ...Array.from({ length: 11 - min }, (_, i) => String(i + min)),
  ];

  page.innerHTML = `<header><h1>${room ? 'Multiplayer race setup' : 'Race'}</h1><nav aria-label="Race setup">
    <button type="button" ${room ? 'id="room-cars-tab"' : 'data-tab="cars"'} aria-pressed="true">Cars &amp; tracks</button>
    <button type="button" ${room ? 'id="room-rules-tab"' : 'data-tab="rules"'} aria-pressed="false">Settings</button></nav></header>
    <fieldset id="${room ? 'room-draft' : 'grid'}" ${room ? '' : 'disabled'}><div id="${cars}">
    ${pane(
      'format',
      'Race format',
      `<div class="format-line"><button type="button" class="mode" aria-disabled="true" title="Browser mode is circuit racing">Mode: Race</button><label class="toggle"><input id="${p}reverse" type="checkbox">Reverse</label></div>
      <div class="distances"><div>Race distance<div class="distance-control"><button type="button" data-nudge="-1" aria-label="Shorter race">-</button><span>${num(p + 'laps', 1, 999)}${select(
        distanceId,
        [
          ['laps', 'laps'],
          ['minutes', 'min + 2 laps'],
          ['kilometers', 'km'],
        ]
      )}</span><button type="button" data-nudge="1" aria-label="Longer race">+</button></div></div>
      <div>Qualifying distance<div class="distance-control locked"><button disabled>-</button><button disabled>Off (laps)</button><button disabled>+</button></div></div></div>`
    )}
    ${pane(
      'tracks',
      'Track',
      `<small class="selected-count"></small><button type="button" class="random-track">Random...</button>
      <div class="track-folder"><button type="button" aria-label="Previous folder">&lt;</button><select aria-label="Track folder"></select><button type="button" aria-label="Next folder">&gt;</button>${pageSizes}</div>
      <div class="track-buttons"></div><div class="track-tools">${room ? '<button type="button" id="room-edit-order">Race order...</button>' : '<button type="button" id="track-details">Track info</button>'}</div>`
    )}
    ${pane(
      'drivers',
      'Drivers',
      `<button type="button" ${room ? 'disabled' : 'id="extended" aria-pressed="false"'} class="extended-grid">Extended grid</button><div class="driver-head"><span>Name</span><span>Car</span><span>${room ? 'Role' : 'Skill'}</span><span>${room ? '' : 'Agg'}</span></div>
      <div id="${room ? 'room-seat-cars' : 'ai-rows'}"></div><div class="driver-actions"><span class="match-options" role="group" aria-label="Match"><span>Match:</span><button id="${p}match" type="button">Cars</button><button id="${p}match-pack" type="button">Pack</button></span>${room ? '' : pageSizes}
      <div>${room ? '<button type="button" id="room-add-seat">Add driver</button>' : '<button disabled>Add human</button> <button type="button" id="add-ai">Add AI</button>'}</div></div>`
    )}
    ${pane(
      'ai',
      'AI',
      `<div class="ai-grid"><div>${skillRows}</div><div>${ai('Catch-up', select('catch-up', ['none', 'low', 'medium', 'high']), 'none')}${ai('Consistency', select('consistency', ratings(0)), 'Profiles')}${ai('Aggression', select('aggression', ratings(1)), 'Profiles')}${ai(
        'Randomness',
        select('randomness', [
          ['0', 'None'],
          ['5', 'Low'],
          ['10', 'Medium'],
          ['20', 'High'],
        ]),
        'None'
      )}</div></div>`
    )}
    </div><div id="${rules}" hidden>
    ${pane('consumables', 'Race settings', consumables.map(([key, name, min, max]) => row(name, num(p + key, min, max))).join(''))}
    ${pane('race-rules', 'Rules', [row('Rewind', locked('Off')), row('Show missing checkpoint', locked('Off')), row('Recovery', locked('Off')), row('Rolling start', onOff('rolling')), row('Slipstream', pick('slipstream', choices(['off', 'low', 'moderate', 'high']))), row('Grid wave time', num(p + 'wave', -0.1, 3, 0.1)), row('Qualifying start', locked('Flying')), row('Qualifying penalty', locked('Off'))].join(''))}
    ${pane('conditions', 'Conditions', conditions)}
    ${pane(
      'season',
      'Season',
      row(
        'Starting order',
        room
          ? select('room-start-order', [
              ['points', 'Points'],
              ['points_reversed', 'Points reversed'],
              ['random', 'Random'],
            ])
          : locked('Seasons only')
      ) + (room ? '<button type="button" id="room-points-tab">Points...</button>' : '')
    )}
    ${pane(
      'track-display',
      'Track display',
      row(
        'Object style',
        pick('objectStyle', [
          ['off', 'Off'],
          ['gr1', 'GR1'],
          ['gr2', 'GR2'],
        ])
      ) +
        row('Start / finish line', locked('Off')) +
        row('Starting grid', locked('Off'))
    )}
    </div>
    <dialog class="setup-dialog random-dialog"><h2>Random tracks</h2><label>Track count <input type="number" value="1" min="1" max="32" required ${room ? '' : 'disabled'}></label><label><input type="checkbox" checked> Current folder only</label><p></p><div><button type="button" data-close>Cancel</button><button type="button" class="random-choose">Select random</button></div></dialog>
    ${
      room
        ? `<dialog class="setup-dialog" id="room-points-pane"><h2>Points</h2><div class="award-columns"><div id="room-awards"></div><div id="room-bonuses"></div></div><button type="button" data-close>Close</button></dialog>
    <dialog class="setup-dialog" id="order-dialog"><h2>Race order</h2><label>Track <select id="room-course"></select></label><button type="button" id="room-add-track">Add track</button><button type="button" id="room-replace">Replace selected</button><select id="room-order" size="6" aria-label="Race order"></select><button type="button" id="room-up">Up</button><button type="button" id="room-down">Down</button><button type="button" id="room-remove">Remove</button><button type="button" data-close>Close</button></dialog><p id="room-edit-error" role="alert"></p>`
        : '<div hidden><select id="track"></select><select id="car"></select><select id="opponentCar"></select><input id="opponents" type="number" min="0" max="23"></div>'
    }
    </fieldset><footer><button type="button" ${room ? 'id="room-cancel"' : 'data-page="home"'}>${room ? 'Cancel' : 'Back'}</button><button type="button" ${room ? 'id="room-apply"' : 'id="start" disabled'}>${room ? 'Apply setup' : 'Start'}</button></footer>`;
  for (const b of page.querySelectorAll('[data-close]')) b.onclick = () => b.closest('dialog').close();
  page.addEventListener('click', (e) => {
    const b = e.target.closest('[data-nudge]');
    if (!b) return;
    e.preventDefault();
    const c = b.parentElement.querySelector('input,select'),
      n = Number(b.dataset.nudge);
    if (c.disabled) return;
    if (c.options) {
      const count = c.options.length;
      c.selectedIndex = c.id === 'skill-mode' ? Math.max(0,Math.min(count - 1,c.selectedIndex + n)) :
        (c.selectedIndex + n + count) % count;
    } else if (n > 0) c.stepUp();
    else c.stepDown();
    c.dispatchEvent(new Event('input', { bubbles: true }));
    c.dispatchEvent(new Event('change', { bubbles: true }));
  });
  const refresh = () => syncRules(page, p);
  page.addEventListener('input', refresh);
  page.addEventListener('change', refresh);
  function focus(panel) {
    page.querySelector('.component-active')?.classList.remove('component-active');
    panel?.classList.add('component-active');
  }
  page.onfocusin = (e) => {
    const panel = e.target.closest('.race-panel');
    if (panel) focus(panel);
  };
  page.addEventListener('click', (e) => {
    if (e.target.closest('header nav')) {
      const first = page.querySelector(el(cars).hidden ? '.consumables input' : '.mode');
      first.focus({ preventScroll: true });
    }
  });
  focus(page.querySelector('.format'));
}
export function syncRules(page, p) {
  const mode = el(p + 'weather').value;
  el(p + 'preset').closest('.race-field').hidden = mode === 'random';
  el(p + 'preset').closest('.race-field').firstElementChild.textContent =
    mode === 'scenario' ? 'Starting weather' : 'Weather';
  el(p + 'trackWeather').closest('.race-field').hidden = mode !== 'random';
  for (const key of ['scenario', 'chance', 'cycle', 'variability']) {
    const c = el(p + key),
      forecast = el(p + 'scenario').value,
      random = mode === 'random' || (mode === 'scenario' && forecast === 'random');
    c.closest('.race-field').hidden =
      key === 'scenario'
        ? mode !== 'scenario'
        : key === 'cycle'
          ? !['scenario', 'random'].includes(mode)
          : !random;
  }
  for (const c of page.querySelectorAll('.race-field input[type=number]')) {
    const fraction = Math.max(0, (c.valueAsNumber - Number(c.min)) / (Number(c.max) - Number(c.min)));
    c.style.setProperty('--fill', fraction * 100 + '%');
    const inherit = c.value === '-1' && c.id.endsWith('collision_damage');
    const label = inherit
      ? 'Use damage'
      : c.id.endsWith('wave')
        ? c.valueAsNumber < 0
          ? 'Auto'
          : Number(c.value).toFixed(1) + ' s'
        : c.value === '0' && c.id.endsWith('dayCycle')
          ? 'Off'
          : c.value === '0' && c.id.endsWith('cycle')
            ? 'Auto'
            : null;
    c.parentElement.dataset.display = label || '';
  }
}
// Folder and page are view state. Selecting a car or cancelling a dialog keeps both in place.
const trackPages = new WeakMap();
export function trackChoices(page, catalog, selected, onPick, onRandom) {
  const folder = page.querySelector('.track-folder select'),
    box = page.querySelector('.track-buttons');
  const groups = [...new Set(catalog.tracks.map((t) => t.group))];
  if (!folder.length) {
    folder.replaceChildren(...groups.map((g) => new Option(g, g)));
    folder.value = catalog.tracks[selected[0]]?.group || groups[0];
  }
  const folderButtons = page.querySelectorAll('.track-folder > button');
  folderButtons.forEach((b, i) => {
    b.disabled = groups.length < 2;
    b.onclick = () => {
      folder.selectedIndex = (folder.selectedIndex + (i ? 1 : -1) + groups.length) % groups.length;
      folder.onchange();
    };
  });
  const items = catalog.tracks.map((track, i) => ({ track, i }));
  function draw() {
    const filtered = items.filter(({ track }) => track.group === folder.value);
    const columns = Math.min(4, Math.max(1, Math.ceil(filtered.length / 11))),
      size = columns * 11;
    const pages = Math.ceil(filtered.length / size),
      current = Math.min(trackPages.get(page) || 0, pages - 1);
    const pager = page.querySelector('.track-folder .page-indicator');
    pager.querySelector('small').textContent = current + 1 + ' / ' + pages;
    pager.querySelectorAll('button').forEach((b, i) => {
      b.disabled = i ? current + 1 >= pages : current === 0;
      b.onclick = () => {
        trackPages.set(page, current + (i ? 1 : -1));
        draw();
      };
    });
    box.style.gridTemplateColumns = 'repeat(' + columns + ',1fr)';
    box.replaceChildren(
      ...filtered.slice(current * size, (current + 1) * size).map(({ track, i }) => {
        const b = document.createElement('button'),
          position = selected.indexOf(i);
        b.type = 'button';
        b.setAttribute('aria-label', track.name);
        b.textContent = (page.id === 'room-editor' && position >= 0 ? position + 1 + '. ' : '') + track.name;
        b.setAttribute('aria-pressed', String(position >= 0));
        b.onclick = () => {
          onPick(i);
          Array.from(box.children)
            .find((btn) => btn.dataset.track === String(i))
            ?.focus();
        };
        b.dataset.track = i;
        return b;
      })
    );
  }
  folder.onchange = () => {
    trackPages.set(page, 0);
    draw();
  };
  page.querySelector('.selected-count').textContent = selected.length + ' selected';
  const dialog = page.querySelector('.random-dialog'),
    count = dialog.querySelector('[type=number]'),
    folderOnly = dialog.querySelector('[type=checkbox]'),
    choose = dialog.querySelector('.random-choose');
  const candidates = () => items.filter(({ track }) => !folderOnly.checked || track.group === folder.value);
  function limits() {
    const available = candidates().length;
    count.max = Math.min(32, available);
    dialog.querySelector('p').textContent = available + ' tracks available';
    choose.disabled = !count.checkValidity() || count.valueAsNumber < 1 || !available;
  }
  page.querySelector('.random-track').onclick = () => {
    count.value = 1;
    limits();
    dialog.showModal();
  };
  folderOnly.onchange = count.oninput = limits;
  choose.onclick = () => {
    const pool = candidates(),
      picks = [];
    for (let n = 0; n < count.valueAsNumber; n++)
      picks.push(pool.splice(Math.floor(Math.random() * pool.length), 1)[0].i);
    if (!picks.length) return;
    folder.value = catalog.tracks[picks[0]].group;
    const inFolder = items.filter(({ track }) => track.group === folder.value);
    trackPages.set(
      page,
      Math.floor(
        inFolder.findIndex((e) => e.i === picks[0]) / (Math.min(4, Math.ceil(inFolder.length / 11)) * 11)
      )
    );
    dialog.close();
    if (onRandom) onRandom(picks);
    else onPick(picks[0]);
  };
  draw();
}
export function driverRow(name, car, slot, pick, remove, ratings) {
  const row = document.createElement('div');
  row.className = 'setup-driver';
  const who = document.createElement('span');
  who.className = 'driver-id';
  who.textContent = name;
  const field = document.createElement('span');
  field.className = 'driver-car';
  const img = document.createElement('img');
  img.alt = '';
  const b = document.createElement('button');
  b.type = 'button';
  b.textContent = car?.name || 'Choose car';
  b.setAttribute('aria-label', slot ? 'Choose driver ' + (slot + 1) + ' car' : 'Choose player car');
  b.onclick = pick;
  field.append(img, b);
  const x = document.createElement('button');
  x.type = 'button';
  x.textContent = 'x';
  x.setAttribute('aria-label', 'Remove ' + name);
  x.disabled = !remove;
  x.onclick = remove;
  row.append(who, field, ...ratings, x);
  return row;
}

export function defaultRules(defaults) {
  const { game, consumables } = defaults;
  return {
    ...consumables,
    time: 'track',
    dayCycle: game.lighting.cycle_minutes,
    weather: game.weather.mode,
    useTrackWeather: game.use_track_weather,
    preset: game.weather.preset,
    scenario: game.weather.scenario,
    chance: game.weather.rain_chance,
    cycle: game.weather.cycle_minutes,
    variability: game.weather.variability,
    rolling: game.rolling_start,
    slipstream: game.slipstream,
    wave: game.extended_grid_wave_time,
    objectStyle: game.force_object_style,
  };
}
const choiceRules = [
  'time',
  'weather',
  'preset',
  'scenario',
  'variability',
  'slipstream',
  'objectStyle',
];
const numberRules = ['dayCycle', 'chance', 'cycle', 'wave', ...consumables.map(([k]) => k)];
// The wave slider's step below 0 s is Auto, saved as "auto".
const AUTO_WAVE = -0.1;
export function writeRules(prefix, rules) {
  for (const key of [...choiceRules, ...numberRules]) el(prefix + key).value = rules[key];
  if (rules.wave === 'auto') el(prefix + 'wave').value = AUTO_WAVE;
  el(prefix + 'rolling').value = rules.rolling ? 'on' : 'off';
  el(prefix + 'trackWeather').value = rules.useTrackWeather ? 'on' : 'off';
}
export function readRules(prefix) {
  const field = (key) => el(prefix + key);
  const rules = { rolling: field('rolling').value === 'on' };
  for (const key of choiceRules) rules[key] = field(key).value;
  for (const key of numberRules) rules[key] = field(key).valueAsNumber;
  if (rules.wave < 0) rules.wave = 'auto';
  rules.useTrackWeather = field('trackWeather').value === 'on';
  return rules;
}
export function applyRules(settings, rules) {
  const game = settings.game;
  game.rolling_start = rules.rolling;
  game.slipstream = rules.slipstream;
  game.extended_grid_wave_time = rules.wave;
  game.force_object_style = rules.objectStyle;
  game.use_track_time = rules.time === 'track';
  if (!game.use_track_time) game.lighting.start_time = Number(rules.time);
  game.lighting.cycle_minutes = rules.dayCycle;
  game.use_track_weather = rules.useTrackWeather;
  Object.assign(game.weather, {
    mode: rules.weather,
    preset: rules.preset,
    scenario: rules.scenario,
    rain_chance: rules.chance,
    cycle_minutes: rules.cycle,
    variability: rules.variability,
  });
  for (const [key] of consumables) settings.consumables[key] = rules[key];
}
