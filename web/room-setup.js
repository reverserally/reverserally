import {
  applyRules,
  consumables,
  defaultRules,
  driverRow,
  readRules,
  rollPackCars,
  syncRules,
  trackChoices,
  weatherPresets,
  writeRules,
} from './setup-view.js';
import { showThumb } from './pickers.js';
// The host publishes catalog indices and bounded race settings. Each browser admits its own assets.
const el = (id) => document.getElementById(id);
const integer = (v, min, max) => Number.isInteger(v) && v >= min && v <= max;
const times = ['track', '480', '720', '960', '1080', '0'];
const weatherModes = ['fixed', 'scenario', 'random'];
const scenarios = ['passing_rain', 'clearing', 'rain', 'showers', 'cloudy', 'random'];
const orders = ['points', 'points_reversed', 'random'];
const bonuses = ['fastest_lap', 'lead_lap', 'most_laps_led'];
const slip = ['off', 'low', 'moderate', 'high'];
const units = ['laps', 'minutes', 'kilometers'];
const saveKey = 'reverserally.web.lobby.setup';
export const distance = (s) =>
  s.length +
  ' ' +
  { laps: s.length === 1 ? 'lap' : 'laps', minutes: 'min + 2 laps', kilometers: 'km' }[s.unit];
export function validateSetup(s, catalog) {
  if (
    !s ||
    !Array.isArray(s.tracks) ||
    !s.tracks.length ||
    s.tracks.length > 32 ||
    !Array.isArray(s.cars) ||
    !integer(s.cars.length, 1, 4) ||
    !s.tracks.every(
      (i) => integer(i, 0, catalog.tracks.length - 1) && catalog.tracks[i].grid_slots >= s.cars.length
    ) ||
    !s.cars.every(
      (i) => integer(i, 0, catalog.cars.length - 1) && catalog.cars[i].path === catalog.cars[s.cars[0]]?.path
    ) ||
    !integer(s.length, 1, 999) ||
    !units.includes(s.unit) ||
    typeof s.reverse !== 'boolean' ||
    !weatherModes.includes(s.weather) ||
    typeof s.useTrackWeather !== 'boolean' ||
    typeof s.preset !== 'string' ||
    !Object.hasOwn(weatherPresets, s.preset) ||
    !scenarios.includes(s.scenario) ||
    !integer(s.chance, 0, 100) ||
    !integer(s.cycle, 0, 60) ||
    !integer(s.dayCycle, 0, 60) ||
    (s.wave !== 'auto' && !integer(s.wave * 10, 0, 30)) ||
    !['off', 'gr1', 'gr2'].includes(s.objectStyle) ||
    !['low', 'medium', 'high'].includes(s.variability) ||
    !orders.includes(s.order) ||
    !Array.isArray(s.positions) ||
    s.positions.length !== 4 ||
    !s.positions.every((v) => integer(v, 0, 100)) ||
    !bonuses.every((k) => integer(s[k], 0, 100)) ||
    !times.includes(s.time) ||
    !slip.includes(s.slipstream) ||
    typeof s.rolling !== 'boolean' ||
    !consumables.every(([key, , min, max]) => integer(s[key], min, max))
  )
    throw Error('Invalid race setup. Check the track grid, car pack and rules.');
  return s;
}
export function initialSetup(catalog, defaults) {
  try {
    const stored = JSON.parse(localStorage.getItem(saveKey));
    if (stored?.catalog === catalog.build)
      return validateSetup(
        { ...defaultRules(defaults), ...stored.setup },
        catalog
      );
  } catch {
    /* Discard an unavailable saved track or pack. */
  }
  const first = Math.max(
    0,
    catalog.cars.findIndex((c) => c.group === 'ReverseRally')
  );
  return {
    tracks: [0],
    cars: Array(Math.min(4, catalog.tracks[0].grid_slots)).fill(first),
    length: defaults.game.race_laps,
    unit: 'laps',
    reverse: false,
    ...defaultRules(defaults),
    order: 'points',
    positions: defaults.points.positions.slice(0, 4),
    ...Object.fromEntries(bonuses.map((k) => [k, defaults.points[k]])),
  };
}
export function carOptions(select, catalog, index) {
  select.replaceChildren();
  catalog.cars.forEach((car, i) => {
    if (car.path === catalog.cars[index].path) select.add(new Option(car.name, i));
  });
  select.value = index;
}
export function editSetup(catalog, setup, members, pickCar, done) {
  const draft = structuredClone(setup),
    page = el('room-editor');
  writeRules('room-', draft);
  el('room-laps').value = draft.length;
  el('room-unit').value = draft.unit;
  el('room-reverse').checked = draft.reverse;
  el('room-start-order').value = draft.order;
  const award = (title, key, value) => {
    const label = document.createElement('label'),
      input = document.createElement('input');
    Object.assign(input, { type: 'number', id: 'award-' + key, min: 0, max: 100, required: true, value });
    label.append(title, input);
    return label;
  };
  el('room-awards').replaceChildren(...draft.positions.map((v, i) => award('Place ' + (i + 1), i, v)));
  el('room-bonuses').replaceChildren(
    ...bonuses.map((k, i) => award(['Fastest lap', 'Lead a lap', 'Most laps led'][i], k, draft[k]))
  );
  el('room-course').replaceChildren(...catalog.tracks.map((t, i) => new Option(t.name, i)));
  function cars() {
    page.querySelector('.drivers h2').textContent = 'Drivers (' + draft.cars.length + '/4)';
    el('room-add-seat').disabled = draft.cars.length >= 4;
    el('room-match').disabled = draft.cars.length < 2;
    el('room-match-pack').disabled = draft.cars.length < 2 || Boolean(catalog.cars[draft.cars[0]].error);
    el('room-seat-cars').replaceChildren(
      ...draft.cars.map((idx, i) => {
        const car = catalog.cars[idx],
          role = document.createElement('span');
        role.textContent = i === 0 ? 'Host' : members.includes(i) ? 'Guest' : 'Open';
        const choose = () =>
          pickCar(
            i,
            car,
            (_, choice) => {
              if (choice.path !== catalog.cars[draft.cars[0]].path)
                draft.cars.fill(catalog.cars.findIndex((c) => c.path === choice.path));
              draft.cars[i] = catalog.cars.indexOf(choice);
              cars();
            },
            'room-editor'
          );
        const remove =
          i > Math.max(...members)
            ? () => {
                draft.cars.splice(i, 1);
                cars();
              }
            : null;
        const row = driverRow(i ? '#' + (i + 1) : 'PLY', car, i, choose, remove, [
          role,
          document.createElement('span'),
        ]);
        showThumb(row.querySelector('img'), car, i);
        return row;
      })
    );
  }
  el('room-add-seat').onclick = () => {
    draft.cars.push(draft.cars[0]);
    cars();
  };
  el('room-match').onclick = () => {
    draft.cars.fill(draft.cars[0]);
    cars();
  };
  el('room-match-pack').onclick = () => {
    draft.cars = rollPackCars(catalog.cars, catalog.cars[draft.cars[0]], draft.cars.length).map((car) =>
      catalog.cars.indexOf(car)
    );
    cars();
  };
  const refreshTracks = () =>
    trackChoices(
      page,
      catalog,
      draft.tracks,
      (i) => {
        const pos = draft.tracks.indexOf(i);
        if (pos < 0 && draft.tracks.length < 32) draft.tracks.push(i);
        else if (pos >= 0 && draft.tracks.length > 1) draft.tracks.splice(pos, 1);
        order(0);
      },
      (picks) => {
        draft.tracks = picks;
        order(0);
      }
    );
  const list = el('room-order');
  function order(selected) {
    list.replaceChildren(...draft.tracks.map((t, i) => new Option(i + 1 + '. ' + catalog.tracks[t].name, i)));
    list.selectedIndex = selected;
    el('room-course').value = draft.tracks[selected];
    refreshTracks();
    el('room-up').disabled = selected <= 0;
    el('room-down').disabled = selected >= draft.tracks.length - 1;
    el('room-remove').disabled = draft.tracks.length <= 1;
    el('room-add-track').disabled = draft.tracks.length >= 32;
  }
  list.onchange = () => order(list.selectedIndex);
  function move(delta) {
    const i = list.selectedIndex,
      j = i + delta;
    [draft.tracks[i], draft.tracks[j]] = [draft.tracks[j], draft.tracks[i]];
    order(j);
  }
  el('room-up').onclick = () => move(-1);
  el('room-down').onclick = () => move(1);
  el('room-remove').onclick = () => {
    draft.tracks.splice(list.selectedIndex, 1);
    order(0);
  };
  el('room-replace').onclick = () => {
    const i = list.selectedIndex;
    draft.tracks[i] = Number(el('room-course').value);
    order(i);
  };
  el('room-add-track').onclick = () => {
    draft.tracks.push(Number(el('room-course').value));
    order(draft.tracks.length - 1);
  };
  el('room-course').ondblclick = () => el('room-add-track').click();
  function tab(name) {
    for (const section of ['cars', 'rules']) {
      el('room-' + section + '-pane').hidden = section !== name;
      el('room-' + section + '-tab').setAttribute('aria-pressed', String(section === name));
    }
  }
  for (const name of ['cars', 'rules']) el('room-' + name + '-tab').onclick = () => tab(name);
  el('room-edit-order').onclick = () => el('order-dialog').showModal();
  el('room-points-tab').onclick = () => el('room-points-pane').showModal();
  el('room-edit-error').textContent = '';
  el('room-cancel').onclick = () => done(null);
  el('room-apply').onclick = () => {
    for (const input of el('room-draft').elements)
      if (!input.closest('.random-dialog') && !input.checkValidity()) {
        const inCars = el('room-cars-pane').contains(input);
        tab(inCars ? 'cars' : 'rules');
        const dialog = input.closest('dialog');
        if (dialog && !dialog.open) dialog.showModal();
        input.reportValidity();
        return;
      }
    Object.assign(draft, readRules('room-'), {
      length: el('room-laps').valueAsNumber,
      unit: el('room-unit').value,
      reverse: el('room-reverse').checked,
      order: el('room-start-order').value,
    });
    draft.positions = draft.positions.map((_, i) => el('award-' + i).valueAsNumber);
    for (const k of bonuses) draft[k] = el('award-' + k).valueAsNumber;
    try {
      validateSetup(draft, catalog);
    } catch (e) {
      el('room-edit-error').textContent = e.message;
      return;
    }
    try {
      localStorage.setItem(saveKey, JSON.stringify({ catalog: catalog.build, setup: draft }));
    } catch {}
    done(draft);
  };
  cars();
  order(0);
  tab('cars');
  syncRules(page, 'room-');
  page.querySelector('.mode').focus();
}
export function roundOptions(catalog, defaults, setup, round, members, grid) {
  const settings = structuredClone(defaults);
  const game = settings.game;
  game.race_distance = setup.unit;
  game['race_' + setup.unit] = setup.length;
  game.reverse_track = setup.reverse;
  game.ai_skill_mode = 'fixed';
  game.ai_skill_randomisation = 0;
  applyRules(settings, setup);
  settings.points.positions.splice(0, 4, ...setup.positions);
  for (const k of bonuses) settings.points[k] = setup[k];
  return {
    track: catalog.tracks[setup.tracks[round]],
    settings,
    roster: setup.cars.map((index, slot) => {
      const car = catalog.cars[index],
        human = members.includes(slot);
      return {
        car: car.path,
        car_index: car.index,
        name: driverName(slot, human),
        short_name: (human ? 'P' : 'A') + '0' + (slot + 1),
        controller: 'human',
        input_slot: slot,
        grid_slot: grid.indexOf(slot),
      };
    }),
  };
}
export function driverName(slot, human) {
  return !human ? 'AI ' + (slot + 1) : slot === 0 ? 'Host' : slot === 1 ? 'Guest' : 'Guest ' + slot;
}
