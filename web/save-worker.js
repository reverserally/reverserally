import sqliteInit from './vendor/sqlite/index.mjs';
import { prepareRace } from './admission.js';

let sqlite, pool, db, sql, version, schema, active;
const filename = '/rr.sqlite';
const profileTable = 'CREATE TABLE browser_profile (id TEXT PRIMARY KEY NOT NULL)';
const rows = (connection, query, bindings = []) => connection.selectArrays(query, bindings);

function layout(connection) {
  return JSON.stringify(
    rows(
      connection,
      "SELECT type,name,sql FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*' ORDER BY type,name"
    ).map(([type, name, sql]) => [type, name, sql.replace(/\s+/g, ' ').trim()])
  );
}
function validate(connection) {
  if (connection.selectValue('PRAGMA user_version') !== version || layout(connection) !== schema)
    throw Error('Unsupported browser save version or database layout.');
  const ids = connection.selectValues('SELECT id FROM browser_profile LIMIT 2');
  if (ids.length !== 1 || !/^[0-9a-f-]{36}$/i.test(ids[0])) throw Error('Invalid saved player identity.');
}
async function openSave() {
  if (db) return;
  const read = async (name) => {
    const response = await fetch(name);
    if (!response.ok) throw Error('Cannot load ' + name);
    return response.text();
  };
  sqlite ??= await sqliteInit();
  pool ??= await sqlite.installOpfsSAHPoolVfs({ name: 'reverserally-saves', initialCapacity: 6 });
  const names = ['laps', 'insert_lap', 'records', 'pace'];
  sql = Object.fromEntries(await Promise.all(names.map(async (name) => [name, await read(name + '.sql')])));
  version = JSON.parse(await read('catalog.json')).database_version;
  if (!Number.isSafeInteger(version) || version <= 0) throw Error('Missing database version.');
  const reference = new sqlite.oo1.DB();
  try {
    reference.exec(sql.laps).exec(profileTable);
    schema = layout(reference);
  } finally {
    reference.close();
  }
  const connection = new pool.OpfsSAHPoolDb(filename);
  try {
    connection.exec('PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON');
    connection.transaction(() => {
      if (
        !connection.selectValue('PRAGMA user_version') &&
        !connection.selectValue('SELECT count(*) FROM sqlite_schema')
      ) {
        connection.exec(sql.laps).exec(profileTable);
        connection.exec({ sql: 'INSERT INTO browser_profile VALUES (?)', bind: [crypto.randomUUID()] });
        connection.exec('PRAGMA user_version=' + version);
      }
      validate(connection);
      // This worker holds the only writer lock. Recover sessions interrupted by closing the tab.
      connection.exec('UPDATE sessions SET closed=1 WHERE closed=0');
    });
    db = connection;
  } catch (error) {
    connection.close();
    throw error;
  }
}

function session(context, rules, raw = JSON.stringify(context)) {
  const id = context.session_id;
  db.exec({
    sql: `INSERT INTO sessions(id,started_unix_ms,track_sha256,track_name,mode,run_source,
    resumed,context_json,rules_sha256) VALUES (?,?,?,?,?,?,?,json_set(?, '$.session_id', ?),?)`,
    bind: [
      id,
      Date.now(),
      context.track_sha256,
      context.track_name,
      context.mode,
      context.run_source,
      0,
      raw,
      id,
      rules,
    ],
  });
}
function insertLap(id, driver, lap) {
  const fields = {
    ...lap,
    session: id,
    participant: driver.id,
    profile: driver.profile_id ?? null,
    name: driver.label,
    controller: driver.controller,
    skill: driver.skill ?? null,
    car: driver.car_name,
    path: driver.car,
    index: driver.car_index,
    hash: driver.definition_sha256,
    completed: Date.now(),
    weather: JSON.stringify(lap.weather),
    sector_ticks: lap.sector_ticks?.length ? JSON.stringify(lap.sector_ticks) : null,
  };
  delete fields.slot;
  const bind = Object.fromEntries(
    Object.entries(fields).map(([key, value]) => [
      ':' + key,
      typeof value === 'boolean' ? Number(value) : value,
    ])
  );
  db.exec({ sql: sql.insert_lap, bind });
}
function closeRace() {
  if (active) db.exec({ sql: 'UPDATE sessions SET closed=1 WHERE id=?', bind: [active.session_id] });
  active = null;
}

function storeProbe({ course, car, name, physics, rules, probe, laps, weather }) {
  const id = crypto.randomUUID();
  db.transaction(() => {
    session(
      {
        session_id: id,
        track_sha256: course,
        track_name: course,
        mode: 'calibration',
        run_source: 'headless',
        resumed: false,
        physics,
        lap_start: 0,
        probe,
      },
      rules
    );
    for (const lap of laps) {
      insertLap(
        id,
        {
          id: 'probe-' + lap.slot,
          label: 'Probe ' + lap.skill,
          controller: 'ai',
          skill: lap.skill,
          car_name: name,
          car: '',
          car_index: 0,
          definition_sha256: car,
        },
        {
          effective: lap.skill,
          peak: lap.skill,
          number: lap.number,
          ticks: lap.end_tick - lap.start_tick,
          start_tick: lap.start_tick,
          end_tick: lap.end_tick,
          sample_tick: lap.start_tick,
          start_tyre: 0,
          end_tyre: 0,
          start_damage: 0,
          end_damage: 0,
          start_fuel: 0,
          end_fuel: 0,
          start_service: 0,
          end_service: 0,
          in_lap: 0,
          out_lap: 0,
          service_ticks: 0,
          pit_stops: 0,
          partial: 0,
          first: 0,
          traffic_fraction: 0,
          traffic_samples: 0,
          wet: 0,
          weather,
          excursion_seconds: null,
          tyre_grip: lap.grip?.tyre ?? null,
          water_grip: lap.grip?.water ?? null,
          sector_ticks: lap.sectors,
        }
      );
    }
    db.exec({ sql: 'UPDATE sessions SET closed=1 WHERE id=?', bind: [id] });
  });
  return null;
}
function records([course, reverse]) {
  const mesh =
    '(SELECT lower(hex(m.mesh)) FROM car_meshes c JOIN meshes m ON m.sha256=c.mesh_sha256 WHERE c.car_sha256=l.car_sha256 AND length(m.mesh)<=8192)';
  const slots = rows(db, sql.records.replace('{mesh}', mesh), [course, +reverse]).map(
    ([centiseconds, driver, ms, car_name, p, , mesh]) => {
      const roster = JSON.parse(p);
      return {
        centiseconds,
        driver,
        car_name,
        date: new Date(ms).toISOString().slice(0, 10),
        colors:
          roster?.primary_color && roster?.secondary_color
            ? [roster.primary_color, roster.secondary_color]
            : null,
        car_mesh_hex: mesh || null,
      };
    }
  );
  while (slots.length < 7) slots.push(null);
  return { available: true, slots };
}
function history(operation, args) {
  if (operation === 'records') return records(args);
  if (operation === 'storeProbe') return storeProbe(args);
  if (operation === 'pace')
    return rows(db, sql.pace, args).map(
      ([
        kind,
        exponent,
        race,
        session,
        track,
        started_ms,
        skill,
        car,
        tyre,
        water,
        damage,
        ticks,
        traffic,
        sectors,
        opening,
        inLap,
        outLap,
      ]) => ({
        probe: kind ? { wet: kind === 'wet', exponent } : null,
        race: !!race,
        session,
        track,
        started_ms,
        skill,
        car,
        grip: tyre != null && water != null ? { tyre, water } : null,
        damaged: !!damage,
        ticks,
        traffic,
        sectors: JSON.parse(sectors) || [],
        opening: !!opening,
        in_lap: !!inLap,
        out_lap: !!outLap,
      })
    );
  if (operation === 'dry' || operation === 'wet') {
    const value = db.selectValue(
      `SELECT json_extract(context_json,'$.probe') FROM sessions
      WHERE mode='calibration' AND track_sha256=? AND json_extract(context_json,'$.probe.car_sha256')=?
      AND json_extract(context_json,'$.probe.version')=? AND json_extract(context_json,'$.probe.kind')=?
      ORDER BY started_unix_ms DESC,id LIMIT 1`,
      [...args, operation]
    );
    if (!value) self.postMessage({ progress: 'Measuring AI pace · ' + operation + ' conditions' });
    if (operation === 'wet') return !!value;
    const probe = value && JSON.parse(value);
    return probe ? { paces: probe.paces ?? [], exponent: probe.exponent } : null;
  }
  throw Error('Unknown history operation');
}
self.browserHistory = (operation, input) => JSON.stringify(history(operation, JSON.parse(input)));

async function restore(bytes) {
  if (!(bytes instanceof Uint8Array) || bytes.length > 256 * 1024 * 1024) throw Error('Invalid save size.');
  const stage = '/restore.sqlite';
  let source;
  try {
    pool.importDb(stage, bytes);
    source = new pool.OpfsSAHPoolDb(stage);
    source.exec('PRAGMA trusted_schema=OFF; PRAGMA query_only=ON');
    validate(source);
    if (
      source.selectValue('PRAGMA quick_check') !== 'ok' ||
      source.selectValue('PRAGMA foreign_key_check') != null
    )
      throw Error('The save failed SQLite integrity checks.');
    const statement = source.prepare('SELECT sha256,mesh FROM meshes');
    try {
      while (statement.step()) {
        const [expected, mesh] = statement.get([]);
        if (!(mesh instanceof Uint8Array) || mesh.length > 8192) throw Error('Invalid saved car mesh.');
        const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', mesh));
        const hash = Array.from(digest, (byte) => byte.toString(16).padStart(2, '0')).join('');
        if (hash !== expected) throw Error('Saved car mesh checksum mismatch.');
      }
    } finally {
      statement.finalize();
    }
    // SQLite wraps the destination in a write transaction and rolls back an incomplete copy.
    const api = sqlite.capi;
    const backup = api.sqlite3_backup_init(db.pointer, 'main', source.pointer, 'main');
    if (!backup) throw Error('Cannot start save restore.');
    let step;
    let finish;
    try {
      step = api.sqlite3_backup_step(backup, -1);
    } finally {
      finish = api.sqlite3_backup_finish(backup);
    }
    if (step !== api.SQLITE_DONE || finish !== api.SQLITE_OK) throw Error('Save restore failed.');
  } finally {
    source?.close();
    pool.unlink(stage);
  }
}
async function dispatch(type, data) {
  try {
    await openSave();
  } catch (error) {
    if (type !== 'prepare') throw error;
    // Keep solo racing available when private browsing, a second tab or a
    // rejected database prevents opening the save. Leave the saved file intact.
    const race = await prepareRace(data);
    race.saveWarning = 'Racing without a local save. ' + (error.message || error);
    return race;
  }
  switch (type) {
    case 'prepare':
      data.localSave = true;
      data.roster[0].profile_id = db.selectValue('SELECT id FROM browser_profile');
      const race = await prepareRace(data);
      self.postMessage({ progress: 'Loading' });
      return race;
    case 'records':
      return records(data);
    case 'begin': {
      const { rules, meshes } = data;
      const context = JSON.parse(data.context);
      context.session_id = data.session;
      db.transaction(() => {
        closeRace();
        session(context, rules, data.context);
        for (const [car, [hash, bytes]] of Object.entries(meshes)) {
          db.exec({ sql: 'INSERT OR IGNORE INTO meshes VALUES (?,?)', bind: [hash, new Uint8Array(bytes)] });
          db.exec({ sql: 'INSERT OR IGNORE INTO car_meshes VALUES (?,?)', bind: [car, hash] });
        }
      });
      active = context;
      break;
    }
    case 'lap':
      if (active?.session_id !== data.session) throw Error('Save session changed before lap write.');
      insertLap(data.session, active.physics.roster[data.lap.slot], data.lap);
      break;
    case 'close':
      closeRace();
      break;
    case 'export':
      return sqlite.capi.sqlite3_js_db_export(db.pointer);
    case 'restore':
      if (active) throw Error('Leave the race before restoring a save.');
      await restore(data);
      break;
    default:
      throw Error('Unknown save request.');
  }
}
let pending = Promise.resolve();
self.onmessage = ({ data: { id, type, data } }) => {
  pending = pending.then(async () => {
    try {
      const result = await dispatch(type, data);
      const buffer = result instanceof Uint8Array ? result.buffer : result?.bytes?.buffer;
      self.postMessage({ id, result }, buffer ? [buffer] : []);
    } catch (error) {
      self.postMessage({ id, error: error.message || String(error) });
    }
  });
};
