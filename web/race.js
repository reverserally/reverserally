import { recordImage } from './pickers.js';
window.raceDiagnosticsEnabled = () => window.raceDiagnostics === true || new URLSearchParams(location.search).has("diagnostics");
// The browser presents read-only observations from the fixed-step session.
const el = (id) => document.getElementById(id);
const node = (tag, text, style) => {
  const element = document.createElement(tag);
  if (text != null) element.textContent = text;
  if (style) element.className = style;
  return element;
};
let race,
  images = [],
  phase = '',
  grid = false,
  pending = null;
let bindings;
const weatherImages = new Map();
const boardRows = [],
  pinValues = [];
const meterNames = ['T', 'D', 'F'];
const meterColors = ['#52d98a', '#ff6b6b', '#ffc94a'];
const car = (slot, kind, css) => {
  const img = node('img', null, css);
  img.alt = '';
  img.dataset.slot = slot;
  img.dataset.kind = kind;
  if (images[slot]?.[kind]) img.src = images[slot][kind];
  return img;
};
function names(slot) {
  const block = node('div');
  block.append(
    node('div', race.drivers[slot].name, 'driver-name'),
    node('div', race.drivers[slot].car, 'car-name')
  );
  return block;
}

window.prepareRaceScreens = (data) => {
  race = JSON.parse(data);
  images = [];
  el('brief-track').textContent = race.track;
  el('brief-distance').textContent = race.distance;
  el('briefing').classList.toggle('compact', race.drivers.length > 6);
  const sorted = race.drivers
    .map((driver, slot) => ({ driver, slot }))
    .sort((a, b) => a.driver.grid - b.driver.grid);
  el('starting-grid').replaceChildren(
    ...sorted.map(({ slot }, i) => {
      const row = node('div', null, 'grid-driver');
      row.append(node('span', i + 1, 'rank'), car(slot, 'preview', 'car-preview'), names(slot));
      return row;
    })
  );
  const record = el('track-record');
  if (race.record) {
    record.replaceChildren(
      ...[race.record, race.holder, race.date || 'Date unknown', race.record_car || 'Car unknown'].map(
        (v) => node('div', v)
      )
    );
    if (race.record_model) record.prepend(recordImage(race.record_model));
  } else record.textContent = race.records_available ? 'No record yet' : 'Records unavailable';
  el('lights').classList.toggle('modern', race.modern);
  buildBoard();
};
function imageUrl(width, height, pixels) {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  canvas
    .getContext('2d')
    .putImageData(new ImageData(new Uint8ClampedArray(pixels), width, height), 0, 0);
  return canvas.toDataURL();
}
window.presentWeatherImage = (label, pixels) => weatherImages.set(label, imageUrl(48, 48, pixels));
window.setRaceDisplay = (hud, modern) => {
  race.hud = hud;
  race.modern = modern;
  el('lights').classList.toggle('modern', modern);
  el('leaderboard').hidden = !hud || !modern;
  el('forecast').hidden = !hud || !el('forecast').childElementCount;
  el('forecast').classList.toggle('classic', !modern);
};
window.presentCarImage = (slot, kind, width, height, pixels) => {
  (images[slot] ||= {})[kind] = imageUrl(width, height, pixels);
  for (const img of document.querySelectorAll('img[data-slot="' + slot + '"][data-kind="' + kind + '"]'))
    img.src = images[slot][kind];
};
window.presentRaceResults = (data, endedFromMenu) => {
  el('complete').hidden = !data || endedFromMenu;
  el('results').hidden = !data || !endedFromMenu;
  if (!data) return;
  const { rows, distance } = JSON.parse(data);
  el('result-track').textContent =
    [...race.track].length > 26 ? [...race.track].slice(0, 23).join('') + '...' : race.track;
  el('result-distance').textContent = distance;
  el('results').classList.toggle('compact', rows.length > 6);
  const body = el('results').querySelector('tbody');
  body.replaceChildren();
  for (const r of rows) {
    const row = body.insertRow();
    row.insertCell().append(node('span', r.rank ?? '-', 'rank'));
    row.insertCell().append(car(r.slot, 'preview', 'car-preview'));
    row.insertCell().append(names(r.slot));
    row.insertCell().append(node('span', r.finish, 'finish'));
    const best = row.insertCell();
    best.append(node('span', r.best ?? '-', 'best ' + r.highlight));
    if (r.lap != null)
      best.append(node('div', 'L' + r.lap + (r.bonus ? ' (+' + r.bonus + ')' : ''), 'lap-number'));
    row.insertCell().append(node('span', r.points + ' p', 'points'));
  }
};

function buildBoard() {
  const board = el('leaderboard');
  board.replaceChildren();
  boardRows.length = pinValues.length = 0;
  const enabled = race.meters.flatMap((yes, i) => (yes ? [i] : []));
  board.style.width = (enabled.length ? 184 + enabled.length * 10 : 178) + 'px';
  board.style.setProperty('--meters', (enabled.length ? 8 + enabled.length * 10 : 0) + 'px');
  const title = node('div', null, 'board-title'),
    record = node('div', null, 'board-record');
  const timer = node('span', null, 'board-pill');
  timer.id = 'board-timer';
  const progress = node('span', null, 'board-pill');
  const value = node('span');
  value.id = 'board-progress';
  progress.append(node('small', 'LAP '), value);
  title.append(node('strong', race.track), timer, progress);
  const distance = node('span', null, 'distance');
  distance.id = 'board-distance';
  record.append(
    node('small', 'TR'),
    node('span', race.record_seconds ?? '--.--'),
    node('span', race.holder, 'holder'),
    distance
  );
  board.append(title, record);
  if (enabled.length) {
    const pin = node('div', null, 'board-pin');
    pin.append(car(race.local_slot, 'hud'));
    for (const i of enabled) {
      const track = node('span', null, 'pin-meter'),
        fill = node('b'),
        number = node('output');
      track.append(fill);
      pin.append(track, number);
      pinValues.push({ i, fill, number });
    }
    board.append(pin);
  }
  const head = node('div', null, 'board-head');
  for (const label of ['POS', 'CAR', 'NAME', 'LAST']) head.append(node('span', label));
  const headings = node('div', null, 'board-meters');
  for (const i of enabled) headings.append(node('span', meterNames[i]));
  head.append(headings);
  board.append(head);
  for (let i = 0; i < race.drivers.length; i++) {
    const row = node('div', null, 'board-row'),
      pos = node('span', null, 'pos'),
      icon = node('span', null, 'icon'),
      img = car(i, 'hud'),
      tag = node('span');
    const name = node('span', null, 'name'),
      last = node('span', null, 'last'),
      meters = node('span', null, 'board-meters');
    const fills = enabled.map((index) => {
      const track = node('span', null, 'meter'),
        fill = node('b');
      track.append(fill);
      meters.append(track);
      return { index, fill };
    });
    icon.append(img, tag);
    row.append(pos, icon, name, last, meters);
    board.append(row);
    boardRows.push({ row, pos, img, tag, name, last, fills });
  }
}
window.presentLeaderboard = (progress, timer, distance, now, next, later) => {
  if (!boardRows.length) return;
  const forecast = now && [now, next, later];
  const weather = el('forecast');
  if (forecast) {
    if (!weather.childElementCount) {
      for (const title of ['NOW', 'NEXT', 'LATER']) {
        const entry = node('span'),
          img = node('img');
        entry.append(img, node('small', title));
        weather.append(entry);
      }
    }
    Array.from(weather.children).forEach((entry, i) => {
      const img = entry.firstChild,
        label = forecast[i];
      if (img.alt !== label) {
        img.src = weatherImages.get(label);
        img.alt = label;
      }
    });
    weather.hidden = !race.hud;
    weather.classList.toggle('classic', !race.modern);
    weather.style.setProperty('--board-width', el('leaderboard').style.width);
    weather.style.setProperty(
      '--board-height',
      38 + (race.meters.some(Boolean) ? 22 : 0) + 16 + 28 * boardRows.length + 'px'
    );
  } else {
    weather.replaceChildren();
    weather.hidden = true;
  }
  el('board-progress').textContent = progress;
  el('board-timer').textContent = timer;
  el('board-timer').hidden = !timer;
  el('board-distance').textContent = distance;
};
window.presentLeaderboardRow = (rank, slot, warning, last, highlight, last_highlight, dnf, flag, service, meters, wet) => {
  if (!boardRows[rank]) return;
  const meterColor = (i) => i === 0 && wet ? '#5fb2ff' : meterColors[i];
  const { row, pos, img, tag, name, last: lapText, fills } = boardRows[rank];
  row.classList.toggle('local', slot === race.local_slot);
  row.classList.toggle('warning', warning);
  pos.textContent = dnf ? 'DNF' : rank + 1;
  pos.className = 'pos ' + highlight;
  name.textContent = race.drivers[slot].short;
  lapText.textContent = last ?? '--.--';
  lapText.className = 'last ' + last_highlight;
  const src = images[slot]?.hud;
  if (src && img.getAttribute('src') !== src) img.src = src;
  tag.className = flag ? 'flag' : 'tag';
  tag.textContent = flag ? '' : service;
  tag.hidden = !flag && !service;
  for (const { index, fill } of fills) {
    fill.style.width = '100%';
    fill.style.height = meters[index] + '%';
    fill.style.background = meterColor(index);
  }
  if (slot === race.local_slot)
    for (const { i, fill, number } of pinValues) {
      fill.style.width = meters[i] + '%';
      fill.style.background = meterColor(i);
      number.value = meters[i] + '%';
    }
};
window.presentStartLights = (count) => {
  el('lights').hidden = !count;
  Array.from(el('lights').children).forEach((lamp, i) => lamp.classList.toggle('on', i < count));
};
window.presentRaceControls = (next, onGrid) => {
  phase = next;
  grid = onGrid;
  el('loading').hidden = true;
  if (phase === 'Paused' && grid) window.dispatchEvent(new Event('race-grid-ready'));
  el('briefing').hidden = !(phase === 'Paused' && grid);
  el('pause').hidden = !(phase === 'Paused' && !grid && !pending);
  el('leaderboard').hidden = !(race?.modern && race.hud);
  el('touch-pause').hidden = phase !== 'Racing' && phase !== 'Countdown';
  if (phase === 'Paused' && !grid && !pending) el('resume').focus({ preventScroll: true });
  if (phase !== 'Paused') {
    pending = null;
    el('decision').hidden = true;
  }
};
function confirmAction(command) {
  pending = command;
  el('pause').hidden = true;
  el('decision-prompt').textContent =
    command === 3
      ? 'Are you sure you want to restart the session?'
      : 'Are you sure you want to end the session?';
  el('decision').hidden = false;
  el('no').focus();
}
export function bindRace(actions) {
  bindings = actions;
  el('release').onclick = el('resume').onclick = () => bindings.command(1);
  el('touch-pause').onclick = () => bindings.command(2);
  el('restart').onclick = () => confirmAction(3);
  el('end').onclick = () => confirmAction(7);
  el('yes').onclick = () => {
    const command = pending;
    pending = null;
    el('decision').hidden = true;
    bindings.command(command);
  };
  el('no').onclick = () => {
    pending = null;
    el('decision').hidden = true;
    el('pause').hidden = false;
    el('resume').focus();
  };
  el('again').onclick = () => bindings.command(3);
  el('complete').onclick = () => {
    el('complete').hidden = true;
    el('results').hidden = false;
    el('back').focus({ preventScroll: true });
  };
  el('pause-options').onclick = actions.options;
  el('back').onclick = actions.back;
  window.addEventListener(
    'keydown',
    (event) => {
      if (el('viewport').hidden || el('viewport').inert || event.repeat) return;
      if (pending && event.key === 'Escape') {
        event.preventDefault();
        event.stopImmediatePropagation();
        el('no').click();
        return;
      }
      if (
        !el('pause').hidden &&
        el('pause').contains(event.target) &&
        ['ArrowUp', 'ArrowDown'].includes(event.key)
      ) {
        const buttons = Array.from(el('pause').querySelectorAll('button:not([hidden])'));
        const i = buttons.indexOf(document.activeElement);
        buttons[
          (Math.max(0, i) + (event.key === 'ArrowUp' ? -1 : 1) + buttons.length) % buttons.length
        ].focus();
        event.preventDefault();
        return;
      }
      if (!el('complete').hidden && event.key === 'Enter') {
        event.preventDefault();
        el('complete').click();
        return;
      }
      if (phase === 'Paused' && !grid && event.key === 'Escape' && event.target.tagName === 'BUTTON') {
        event.preventDefault();
        el('resume').click();
        return;
      }
      if (event.target.tagName === 'BUTTON') {
        if (event.key === 'Enter') {
          event.preventDefault();
          event.stopImmediatePropagation();
          event.target.click();
        }
        return;
      }
      if (event.key === 'Enter' && (phase === 'Finished' || phase === 'Paused')) {
        event.preventDefault();
        if (phase === 'Finished' && el('results').hidden) return;
        (phase === 'Finished' ? el('back') : el(grid ? 'release' : 'resume')).click();
      }
    },
    true
  );
}
