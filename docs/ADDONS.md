# Add-on interface

Add-ons hand the game one race at a time and read official outcomes back
through files or a local web server. The game owns racing, scoring and the
data folder. Each add-on manages its own progression.

| Need | Interface |
| --- | --- |
| Create a browser add-on | [Develop an add-on](#develop-an-add-on) |
| Use the server from JavaScript | [Calling the API](#calling-the-api) |
| Save progress and restore backups | [Save slots](#save-slots) |
| Run a browser-based add-on | [Local web add-ons](#local-web-add-ons) |
| Find the player's data and the game version | [Data folder and versions](#data-folder-and-versions) |
| List the cars and tracks a request can name | [Catalog](#catalog) |
| Render car and track thumbnails | [Preview export](#preview-export) |
| Race one event and get its outcome | [Race requests](#race-requests) |
| Carry damage, fuel and tyre wear between events | [Starting condition](#starting-condition) |
| Change a car's power, downforce, balance or grip | [Car tuning](#car-tuning) |
| Run a career on top of single races | [Career modes](#career-modes) |
| Read every official result | [rr.sqlite views and result files](RESULTS.md) |
| Keep your own data in a season, or edit one | [Season files](#season-files) |
| Validate the JSON files you write or read | [Schemas](#schemas) |

## Data folder and versions

The examples use the development executable name `reverserally-game`.
In the portable package, use `reverserally` (`reverserally.exe` on Windows).

`reverserally-game --print-data-dir` prints the data folder a launch with the
same options would use and exits without reading or upgrading it. It follows
`--data-dir`, `REVERSERALLY_DATA_DIR` and the player's saved choice. `rr.sqlite`,
`results/`, `seasons/` and `settings/profiles/` are inside it. Pass the same
`--data-dir`, if any, to every launch.

`reverserally-game --version` prints the build, which results and the catalog
report as `game_version`. Each format also carries its own version. Race
requests, result files, preview manifests and the catalog use `schema: 1`.
Results views end in `_v1`, and season files name the release that last
changed them. The game refuses unknown request schemas, so check the version
of each format you use.

## Local web add-ons

Start `tools/reverserally-server` in a
[portable installation](SETUP.md#make-a-portable-directory). On Windows,
double-click `reverserally-server.exe`. The add-on picker opens in your
default browser. Choose an add-on to open it in a new tab. Keep the server
window open while you play. If the browser doesn't open, use the picker
link printed in that window. Pass `--no-browser` for automated runs.

**Quick Race** is a built-in example. Choose a car, track, driver, AI opponents
and lap count. Start the race, then leave it in the game to see the outcome in
the browser. Guest leaves profile statistics unchanged. The game still records
official results for completed races. A saved human profile uses its own
controls and participates in the usual statistics.

The picker shows the installation folder under **How to install an add-on**.
Unzip trusted add-ons into the [data folder](#data-folder-and-versions) so each
has an `addons/<name>/index.html`. Use 1 to 64 ASCII letters, digits, hyphens
or underscores for the folder name. **Refresh** discovers newly installed
add-ons and revokes links for removed ones. Restart the server for catalog
changes. No Node.js, Python or separate database server is needed.

The server listens only on `127.0.0.1:17626`. Use `--port 0` for a free port.
It asks the game for its data folder unless given `--data-dir`. Only one
bridge can own a data folder at a time. Leave it running until any launched
game exits. Stopping the bridge does not stop that game.

**Trust and authentication.** The picker link gives access to all launch
links. It and each add-on have separate random tokens in their URL fragments.
Treat links as private. Tokens expire with the
server. All installed pages share an origin and can access the same browser
storage. Only install add-ons you trust with your profiles, race history and
ability to launch races. Use the storage API below for separate save files.
The bridge checks the exact Host and any Origin, requires the same origin
on writes and offers no cross-origin access. It does not serve external sites,
directory listings, hidden files or symlinks. Use relative static asset URLs
with ASCII letters, digits, dots, underscores and hyphens in each path segment.
Files are limited to 16 MiB. HTML, CSS, JS modules, JSON, common web images
and WOFF2 fonts are supported. Bundle scripts locally.

### Develop an add-on

1. Copy the package’s `tools/quick-race/` folder to `my-career/` beside
   `tools/`. You can also save the [Quick Race source](../resources/quick-race/index.html)
   as `my-career/index.html`. No build step is needed.
2. If the server is running, finish any race and press **Ctrl+C** in the
   server window. This guide also opens offline from `tools/add-ons.html`.
3. Open a terminal in the package folder and start the server with your copy.

   ```sh
   tools/reverserally-server --addon-dir ./my-career
   ```

4. Choose **my-career** marked **Development** in the new picker. Edit
   `my-career/index.html` and reload the add-on tab to see your changes.

You can also set `REVERSERALLY_ADDON_DIR` to the folder path. The flag
overrides the environment variable. Relative paths start at the working
directory. Point to one folder containing `index.html`, such as a frontend
build's output directory. Keep private files out of it. The same static
file rules apply as for installed add-ons.

The development folder and built-in example have separate launch links,
race status and storage from installed add-ons. Development storage follows
the folder's absolute, resolved path. Moving it starts a separate save.
The game still uses its usual profiles, assets and results. To isolate those
too, use `--data-dir` with a disposable copy of the game data.

### Calling the API

Here is a minimal `index.html` that shows the first car in the catalog.

```html
<!doctype html>
<title>Garage</title>
<img id="car" alt="">
<script type="module">
  const token = location.hash.slice(1)
  const headers = { Authorization: 'Bearer ' + token }
  async function get(path) {
    const response = await fetch('/api/v1/' + path, { headers })
    if (!response.ok) throw new Error((await response.json()).error)
    return response
  }
  const { cars, tracks } = await (await get('catalog')).json()
  if (cars.length) {
    const png = await (await get('previews/' + cars[0].id + '.png')).blob()
    const img = document.querySelector('#car')
    img.alt = cars[0].name
    img.src = URL.createObjectURL(png)
  }
</script>
```

All API requests need that Authorization header. Send JSON bodies with
`Content-Type: application/json`, up to 256 KiB for races or 4 MiB for
[save slots](#save-slots). Errors carry an `error`
message. Routes below are relative to `/api/v1/`.

| Request | Response |
| --- | --- |
| `GET catalog` | [Catalog](#catalog) of usable entries, with opaque `id` replacing `path`. Omits `data_dir` and warnings. |
| `GET previews/<id>.png` | [Preview](#preview-export) of a car with default paints (256 px) or the authored track camera view (512 × 288 px). Append `?view=map` for a CPU-only track map. |
| `GET profiles` | `profiles` with `profile_id`, name, short name, controller and colours. |
| `GET results?after=0` | Current results in publication order. Each item gives `sequence`, `result_id`, `track_name`, `completed_unix_ms` and nullable `request_id`. |
| `GET results/<result_id>` | Official `result` snapshot and `is_current`, including invalidated history. |
| `GET events?after=0` | [Publication and invalidation events](RESULTS.md#discovery-and-consumption) in sequence order. |
| `POST race` | [Race request](#race-requests) with catalog IDs in `track` and each supplied `car`. Omit `car_index`, `car_name` and `statistics_epoch`. |
| `GET race` | This add-on's latest launch in this server session, or 404 before the first. |
| `GET storage` | This add-on's saved names in alphabetical order, e.g. `{"schema":1,"slots":["main","season-2"]}`. |
| `GET storage/<slot>` | The saved JSON object and its `ETag` header. Missing saves return 404. |
| `PUT storage/<slot>` | Create or atomically replace one JSON object. Returns the saved version's `ETag`. |
| `DELETE storage/<slot>` | Delete the slot and all its backups. Send no body. |
| `GET storage/<slot>/backups/<n>` | Read a previous version, from 1 (newest) to 3 (oldest). Missing backups return 404. |

Track images default to `?view=camera`. The bridge only starts the game's
offscreen renderer on a cache miss. The disk cache distinguishes the asset,
view, palette and build. If the graphics adapter is unavailable, the camera
request fails and the add-on can explicitly request the map.

The results and events queries each return up to 100 `items`. Pass the last sequence as
`after` to continue. Missing result views give empty lists. Use `events` for
incremental sync so a repeat can undo a previous result. The bridge opens
`rr.sqlite` read-only and accepts no SQL from the client.

For example, if the catalog has both cars and tracks, a button handler in
the module above can launch a one-lap race.

```js
const response = await fetch('/api/v1/race', {
  method: 'POST',
  headers: { ...headers, 'Content-Type': 'application/json' },
  body: JSON.stringify({
    schema: 1, request_id: crypto.randomUUID(), laps: 1, track: tracks[0].id,
    roster: [{ profile_id: 'guest', car: cars[0].id, controller: 'human' }]
  })
})
```

A malformed request returns 400. A second launch while racing returns 409.
On 202, poll `GET race` while `status` is `running`. Check `request_id` before
using the final [result](#result-file). Game-side validation or a crash can
still yield `failed`. Completed races remain discoverable through the
official results even after the bridge closes.

### Save slots

Each add-on can keep up to 32 slots. Use 1 to 64 lowercase ASCII letters,
digits, hyphens or underscores for each slot name. A single-save add-on can
always use `main`. The bridge chooses the folder from the launch token.
For example, the installed add-on `career` saves `main` to
`addon-data/saves-career/slot-main.json` in the RR data folder. Keep the
installation folder name stable across updates. The bridge checks for a JSON
object of at most 4 MiB per slot. The add-on owns its format and upgrades.

Create with `If-None-Match: *`. For an update or deletion, send `If-Match`
with the exact `ETag` from the last read or successful write, including its
quotes. The tag identifies the file contents and survives server restarts.
Missing conditions return 428. A changed or deleted save or a second attempt
to create an existing slot returns 412. Reload and resolve the conflict before
retrying. Creating a 33rd slot returns 409.

For example, using the authorization headers from [Calling the API](#calling-the-api),
this function creates a save on the first visit and updates it on later visits.

```js
async function visit() {
  const url = '/api/v1/storage/main'
  const current = await fetch(url, { headers })
  const create = current.status === 404
  if (!create && !current.ok) throw new Error((await current.json()).error)
  const state = create ? { visits: 0 } : await current.json()
  state.visits++
  const condition = create ? { 'If-None-Match': '*' }
                           : { 'If-Match': current.headers.get('ETag') }
  const saved = await fetch(url, {
    method: 'PUT',
    headers: { ...headers, ...condition, 'Content-Type': 'application/json' },
    body: JSON.stringify(state)
  })
  if (!saved.ok) throw new Error((await saved.json()).error)
  return state
}
```

Before replacing a save, the bridge rotates up to three copies beside it
(`slot-main.bak1.json` through `slot-main.bak3.json`). Identical writes
leave the backups alone. To restore, read the current slot for its tag,
fetch the desired backup and PUT the backup body to the slot with the
**current slot's** tag. You can also create a different slot from that body.
Deleting a slot removes its backups too.

## Catalog

```sh
reverserally-game --catalog catalog.json
```

`--catalog` writes every car and track the menu would list, then exits
without opening a window. It reads the data folder's `assets/` and the
external collection the settings select, as the menu does. The file must not
exist yet.

| Field | Contents |
| --- | --- |
| `schema` | `1` |
| `game_version` | This build, as results record it |
| `data_dir` | The data folder, as `--print-data-dir` prints it |
| `cars` | One item per car in each valid pack |
| `tracks` | One item per track file |
| `warnings` | Files that could not be read |

A car has its pack's `path` and `group` (the pack name), `name`,
`index`, `sha256` (the definition identity results report as
`car.sha256`), `hd` and `stats`: estimated `top_speed`, `acceleration`
(the average speed over a 100 m standing start), `tarmac_cornering` and
`offroad_cornering` in metres per second, and `mass` in kilograms. A car
that cannot race has `error` instead of `stats`.

A track has `path`, `name`, `group` (its folder), `grid_slots`, `gr2`,
`ai_route` (AI drivers can race it), `pit_crews` (cars can be serviced),
`lap_meters` and `course_sha256`. `course_sha256.forward` and `.reverse`
are the identities results report as `track.sha256` for each `direction`,
under the player's object-style setting; `reverse` is null for a track that
cannot be reversed. A track that cannot race has `error`.

Paths are absolute, so a race request can use them as they are, with a car's
`index` as the roster entry's `car_index`.

## Preview export

Run `reverserally-game --previews previews.json` with the desktop game.
Exports run without a window, simulation or settings writes. Cars and maps
run entirely on the CPU. Only an explicit track camera request needs a
graphics adapter. The game reads the selected data folder's palette choice. The
usual `--data-dir`, `--settings` and `--palette` overrides apply.

```json
{"schema":1,"items":[
  {"kind":"car","path":"assets/cars/RR/ReverseRally.car","index":1,
   "model":"hd","primary_color":[240,40,20],"secondary_color":[250,220,70],
   "size":256,"output":"coupe.png"},
  {"kind":"track","path":"assets/tracks/RR/Aragon.track",
   "view":"camera","size":512,"output":"aragon.png"}
]}
```

Use absolute input paths from the catalog or paths relative to the manifest.
Car indices start at zero. The default `auto` uses embedded HD when available.
An unreadable HD model or a missing model requested with `hd` fails that item.
Use `sd` for the standard mesh. Omitted RGB triples use the default driver paints.
The width (`size`) is 32 to 512 pixels. Cars and maps are square. Track items
accept two views.

- `"view":"map"` is the CLI default. It shows authored surfaces, water and
  shaded elevation from above, without scenery.
- `"view":"camera"` uses the track's [race camera](FORMATS.md#authored-camera)
  at its initial zoom in a 16:9 viewport (height rounded to whole pixels).
  The game renders terrain, water, scenery and shadows with fixed preview
  lighting, without cars or HUD. The PNG has a transparent background and
  antialiased edges. Camera items in one batch share the same offscreen renderer.

The UTF-8 manifest is limited to 256 KiB and 1 to 128 items. Unknown fields
and malformed manifests abort the batch. Each output must be a new filename
beside the manifest, with 1 to 80 ASCII letters, digits, hyphens or underscores
followed by `.png`. Each file is published atomically. Check stdout for
`{"schema":1,"items":[{"output":"coupe.png","error":null}]}` in request order.
An item error such as a bad index, size, output name or missing file gives a
message in `error` and the remaining items still run. Any failure exits with
code 1. A batch that cannot start reports the reason on stderr.

## Race requests

```sh
reverserally-game --race career/round-3.json --result career/round-3.result.json
```

`--race` starts the request's race straight away through the stages race
setup's Start uses: qualifying when the request asks for it, then the race,
both with briefing, results and Restart. Leaving the race closes the game
instead of opening Home. The game reads the player's data folder as usual, so
`--data-dir` and `--settings` still apply; the request does not change the
player's saved race setup. Options that choose another session, such as
`--track`, `--roster`, `--laps` or `--seed`, are refused with `--race`.

The process exit code reports what happened:

| Exit code | Status | Meaning |
| --- | --- | --- |
| 0 | `completed` | The race finished and published its official result |
| 2 | `abandoned` | The player left, or closed the window, before a result |
| 1 | `failed` | The request could not race; `error` says why |

### Request file

A request is a UTF-8 JSON object of at most 256 KiB. Unknown fields are
refused, so a typo fails instead of racing different rules.

| Field | Contents |
| --- | --- |
| `schema` | `1` |
| `request_id` | 1 to 80 ASCII letters, digits or hyphens; echoed in the result |
| `track` | Track path |
| `laps`, `minutes` or `kilometers` | Exactly one, 1 to 999 |
| `roster` | One to 24 drivers in grid order |
| `reverse` | Optional, `true` races the track in reverse |
| `qualifying` | Optional; absent means no qualifying |
| `seed` | Optional world seed |

These optional rules use the same JSON as the field of that name in
[default-settings.json](../settings/default-settings.json):
`weather`, `lighting`, `use_track_time`, `use_track_weather`, `rolling_start`,
`slipstream`, `blue_flags`, `missed_checkpoints`, `rally`,
`extended_starting_grid`, `extended_grid_wave_time` (all under `game`), and
`points` and `consumables` (top level). `race_setup` takes a saved season's
`race_setup` object: rewind, recovery and the AI skill choices. A rule left out
races as the player's race setup last saved it, so set every rule your add-on
depends on. Rally stages need `laps` and no qualifying.

Paths are relative to the request file's folder, absolute, or start with
`${REVERSERALLY_EXTERNAL_ASSETS}/` to name a file under that environment
variable's folder. The track and every car must exist when the game starts.

### Roster

Each driver is a `--roster` entry (`crates/engine/src/assets/launch.rs`), such as
`{"profile_id":"rookie-7","name":"A. Rookie","car":"cars/hatch.car","car_index":2,"controller":"ai","skill":60}`.
Every driver needs a unique `profile_id` of 1 to 80 letters, digits or hyphens,
and none may set `grid_slot`.

- A `profile_id` naming one of the player's profiles races as that profile:
  its car, colours, controls, AI settings and statistics fill whatever the
  entry leaves out, and the race counts in that profile's statistics. Each
  profile is `settings/profiles/<id>.json` in the data folder.
- Any other ID is the add-on's own driver. It needs a `car`, appears in results
  under that `profile_id` and no profile records statistics for it.
- AI drivers default to skill 100. Humans take input slots in roster order
  unless an entry sets `input_slot`.
- `start_condition` starts the car damaged, part-fuelled or on worn tyres; see
  below.
- `car_tuning` scales the car's handling parameters; see below.

The roster order is the starting grid, and the qualifying order when
`qualifying` is on; qualifying times then set the race grid.

### Starting condition

A roster entry's optional `start_condition` carries a car's state in from an
earlier event, such as the previous stage of a rally:

```json
"start_condition": {"damage_raw": 21000, "fuel_raw": 40000, "tyre_condition_raw": 52000}
```

The values are the vehicle model's raw units, the same ones lap history
records in `start_damage_raw`, `end_fuel_raw` and the like:

| Field | New car | Limit |
| --- | --- | --- |
| `damage_raw` | 0 | below 65208, which the meters show as 100% and which retires a car under terminal damage |
| `fuel_raw` | 65535, a full tank | above 0 |
| `tyre_condition_raw` | 65535, new tyres | 0 is worn out |

A field left out starts new. The condition applies to every session the roster
starts, qualifying included, and Restart repeats it. Damage and worn tyres act
whatever the consumables settings, since the cars drive with what they have;
fuel weighs `consumables.fuel_mass` and runs down only with fuel use. Pit crews
service the car as usual, so a stage without a pit line keeps its damage.

Each result participant reports `start_condition` and `end_condition` in the
same units. The end condition is the car's state when the result is
published, once the last driver finishes or retires. A rally add-on copies it,
less whatever repairs it grants between stages, into the next stage's request.

### Car tuning

A roster entry's optional `car_tuning` multiplies the car's own handling
parameters, such as a career developing a team's car between rounds or
seasons:

```json
"car_tuning": {"power": 1.06, "downforce": 0.92, "balance": 1.03, "grip": {"tarmac": 1.02}}
```

Each multiplier is 0.5 to 2; a field left out, or 1, keeps the car's value.
The fields are the record's parameters ([FORMATS](FORMATS.md#cars)):
`air_resistance`, `downforce`, `power`, `top_speed`, `sliding`, `mass`
and `balance`, and `grip` and `slowdown` objects keyed by FORMATS' surface
names. Each product is rounded to the record's float32. The catalog's
`stats` stay the stock car's.

The tuned car is a different car to the game. Its definition SHA-256, which
results report as `car.sha256` and `car_sha256`, differs from the
catalog's, so lap history, ghosts and the adaptive AI baseline keep it apart
from the stock car and from other tunings; track records, which any car can
set, count its laps like an edited car's. A player's tuned car
starts its own baseline evidence, so the first race against AI in each new
tuning on a course waits for the AI probe. Appearance is unchanged, so HD
models still draw, in replays too, and replays play the tuned car. Restart
repeats the tuning. Multiplayer lobbies refuse a tuned car.

### Result file

`--result FILE` names a new file in an existing folder; an existing file is
refused at launch. When the game closes it writes, atomically:

```json
{"schema": 1, "request_id": "career-round-3", "status": "completed",
 "error": null, "result": {"result_id": "...", "participants": []}}
```

`result` is the race's published snapshot, the same object as `snapshot_json`
in [rr.sqlite](RESULTS.md) and the `results/` file of that result, and `null`
unless the status is `completed`. The snapshot names the request in
`request.id`, so an add-on that lost its result file can find the race in the
results feed. `error` is the reason for `failed`, otherwise `null`. A Restart
after the finish repeats the race; only the outcome on screen when the game
closes counts, and the earlier result is invalidated like a repeated season
round.

A request the game rejects before opening, such as a missing track, writes no
result file: the process exits with code 1 and prints the reason to standard
error. A crash writes no file either; check the exit code before reading.

The race runs as a one-round series, like a race-setup race with qualifying,
so the snapshot's `season` context carries a generated series ID rather than
one of the player's seasons.

## Career modes

A career add-on, such as one that buys cars and enters championships, needs no
profiles of its own:

- The player races as their own profile: its `profile_id` with the `car` and
  `car_index` the career chose. The profile supplies the name, colours,
  controls, statistics and the adaptive AI baseline, and the request changes
  nothing in it.
- Opponents are the add-on's own drivers, with the IDs, names, cars, colours
  and AI ratings it gives them.
- `race_setup` and the rule fields set the difficulty, so the race does not
  depend on the player's last race setup.
- `start_condition` and each result's `end_condition` carry damage, fuel and
  tyre wear between events.
- A web add-on can keep progress such as money and a garage in a
  [save slot](#save-slots). File-based add-ons can use their own files
  or a season's `addons` object.

The game owns profile files; add-ons do not write them. A human driver whose ID
names no profile records no statistics and races against the configured AI
baseline instead of the adaptive one.

## Season files

Seasons are `seasons/season-<nanoseconds>.json` in the data folder; a finished
season moves to `seasons/finished/`. `crates/core/src/seasons.rs` owns the format.
`schema` names the release that last changed it: the game upgrades older
files (see data upgrades) and refuses newer ones
and unknown fields. AI skill seeds are decimal strings, so readers that round
integers above 2^53 keep them exact.

Keep your add-on's data in the top-level `addons` object, under a key of
your own, such as `"addons": {"season-centre": {...}}`. The game keeps it
as written and never interprets it.

The game saves a season whenever a round starts, ends or repeats, while the
file may be open in an add-on. Each save reads the file again and merges: what
the game changed since it last read or saved the file replaces that field, and
every other change the file has kept survives. Lists of the same length merge
item by item. A file that no longer parses, validates or names the same
season, drivers and number of rounds is kept beside the season as
`<name>.json.conflict-<stamp>`, and the game's version replaces it. Write
the file atomically, to a temporary file then a rename, so the game never
reads half of it.

## Schemas

`schemas/` beside the executable, and at the top of the source tree, holds a
JSON Schema (draft 2020-12) for each file format above:

| Schema | File |
| --- | --- |
| `race-request.v1.json` | A [race request](#request-file) |
| `race-result.v1.json` | The [`--result` file](#result-file) |
| `result-snapshot.v1.json` | A published result: the result file's `result`, `snapshot_json` and `results/<result_id>.json` |
| `result-invalidated.v1.json` | `results/<result_id>.invalidated.json` |
| `previews.v1.json` | A [preview manifest](#preview-export) |
| `catalog.v1.json` | The [catalog](#catalog) |

The `v1` in a name is the format's `schema` value. `race-result.v1.json`
refers to `result-snapshot.v1.json` by relative path, so keep them in one
folder. The request schema refuses unknown fields, as the game does. The others
accept fields they do not name, since a later release may add some, and mark
the fields older snapshots lack as optional.

A schema checks structure and ranges. The game also checks that paths exist,
that profile IDs are unique, that only AI drivers set `skill` and only humans
set `input_slot` or bindings, and that rally stages have no qualifying, so it
can still refuse a request that passes. Season files have no schema: their
format changes with releases.

Tests compare the schemas with what the game reads and writes, so a change to
one of these formats changes its schema in the same commit.
