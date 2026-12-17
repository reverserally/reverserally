# Official race results for add-ons

Completed live single races and saved season rounds are recorded automatically in
`rr.sqlite` in the selected data directory. Options → Files → Data path
shows/selects that location; Local is beside the executable, Global is per-user,
and Custom uses the selected directory. `--data-dir` / `REVERSERALLY_DATA_DIR`
override it. The same outcomes are also
[mirrored as JSON files](#result-files) for add-ons that cannot read SQLite.

Use a read-only SQLite connection and short transactions. WAL permits concurrent
game writes and add-on reads on the same computer. Open the live database with
its adjacent `-wal` / `-shm` files available; do not copy only the main file while
the game is running, and do not mark a changing database `immutable`. Add-ons must
not write game tables. A new database acquires the result views on its first live
race. Existing lap databases acquire the new tables without resetting lap data.
Historical races are not backfilled.

## Version 1 interface

The supported interface consists of these views:

| View | Contents |
| --- | --- |
| `current_results_v1` | Currently effective completed outcomes |
| `results_v1` | All published snapshots, including invalidated history; `is_current` distinguishes them |
| `result_participants_v1` | One row per participant, including DNF and drivers without profiles |
| `result_laps_v1` | Complete scored lap times captured in each snapshot |
| `result_events_v1` | Ordered changes, with monotonically increasing `sequence` |

`results_v1` exposes `schema_version`, `result_id`, `session_id`,
`completed_unix_ms`, `session_type`, `run_source`, `track_sha256`, `track_name`,
`direction`, `season_id`, `round_number`, `profile_statistics_eligible`,
`rewind_used`, `distance_json`, `rules_json`, `snapshot_json`, and `is_current`.
The JSON columns are database values, not a separate export. The snapshot has
`schema: 1`, `status: completed`, `tick_rate_hz: 100`, game/physics versions,
track identity, captured rules, optional season context and all participants.
A race started from a [race request](ADDONS.md#race-requests) also has
`request: {"id": <request_id>}`.
Future incompatible interfaces will use a different view suffix; consumers should
check the version rather than inspect internal tables.

The course SHA-256 hashes authored main data and driving direction, excluding the
entire saved-record trailer: lap times/names, embedded cars, timestamps and
signatures. Saving or resetting records preserves it; authored edits change it,
and Forward/Reverse have separate identities. Whole-file hashes remain separate
asset-provenance checksums. Car SHA-256 is
the car-definition identity; car index and name are also captured. Names and car
choices describe the completed race and do not change when a profile is edited.

Participants expose `participant_id` (session-local), nullable persistent
`profile_id`, `driver_name`, `controller`, `car_name`, `car_sha256`, `car_index`,
nullable one-based `position`, `status` (`finished` or `dnf`), one-based
`display_order`, `completed_laps`, `elapsed_ticks`, nullable `best_lap_ticks`,
`fastest_lap`, `position_points`, `fastest_lap_points`, and total `points`.
DNF drivers, including cars terminal damage
retired, have no finishing position and earn no points. A season round marks a
retired driver `retired`: it stopped where terminal damage held it, any time
before the race's finish deadline. Lapped finishers keep
their official position. Finish ties preserve the race manager's order, including
crossing fractions and roster-order tie-breaking. All eligible drivers tied for
fastest lap receive the award; its boolean remains meaningful with a zero-point
bonus. Reverse best laps exclude the initial grid-to-finish partial lap.

Snapshot participants additionally contain `laps_led`, `lead_lap_points`,
`most_laps_led`, `most_laps_led_points`, `pole`, `pole_points`, `penalty_laps`,
`penalty_ticks`, `start_condition` and `end_condition` in `snapshot_json`. The
two conditions hold `damage_raw`, `fuel_raw` and `tyre_condition_raw` as the
car started and as it stood at publication; see
[starting condition](ADDONS.md#starting-condition). Under the
time-penalty rule
(`rules_json.launch_options.missed_checkpoints` is `time_penalty`),
`penalty_laps` lists the one-based lap of each missed checkpoint and
`penalty_ticks` their total, which ranks finishers on the same lap with
`elapsed_ticks`; `elapsed_ticks` itself excludes it. Those laps are never
`best_lap_ticks`. `pole` marks the driver qualifying put on pole, even if they
retired or the bonus is disabled; `pole_points` is that driver's captured bonus
when they finish. Races without qualifying have no pole.
`laps_led` counts scored laps led at the finish line, even if either award is
disabled or the driver later retires. `lead_lap_points` is the one-time bonus
for eligible finishers. `most_laps_led` identifies the eligible driver with the
highest count, using finishing position for ties, even when its bonus is disabled.
It is false for everyone if no lap was led or none of the drivers with the highest
count finished. `most_laps_led_points`
is that driver's captured bonus. Total `points` in the participant view includes
all bonuses. These JSON fields are absent from older snapshots. A repeated round
retains captured rules and replaces the affected result without awarding profile
points twice.

Simulation times are integer 100 Hz ticks: divide by 100 for seconds. Elapsed
time follows the race clock, including a later starting wave's delay; for DNF it
is the elapsed clock at the finish deadline. Rally stages are identified by
`rules_json.launch_options.rally.enabled`. Their `elapsed_ticks` excludes the wait
before the driver's release and includes the entire selected stage distance.
Unreleased DNF drivers have zero elapsed time. Rally finishers rank by this total,
and all position, fastest-lap, lead-a-lap, most-laps-led and pole awards are
zero. Saved rally seasons rank accumulated stage times, with fewer unfinished
stages ahead of more DNFs; unfinished stages contribute elapsed time. Profile
season places use that same ranking. Stage rules capture the per-lap driver limit
in `rally_lap_limit_ticks` and have a null shared `finish_timeout_ticks`.
Missed-checkpoint penalties add to rally rankings and season stage totals.
Wall-clock timestamps use Unix
milliseconds. Lap numbers start at 1. Scored initial laps are included in lap
history even when excluded from best-lap eligibility.

`distance_json` distinguishes `laps`, `time` (minutes plus two laps), and
`kilometers` (requested kilometers, course length and calculated target laps).
`rules_json` contains captured points, physics settings, launch options, lighting
and finish timeout. Saved seasons expose their permanent ID and one-based round
occurrence number, which distinguishes repeated track selections. Unsaved menu
track sequences expose round context in the snapshot with a null season ID.

`profile_statistics_eligible` describes the game's existing statistics policy,
not whether the outcome has been committed to every profile file. Live rewind
disables profile statistics; its eventual result remains available with
`rewind_used=1`. Consumers can choose their own eligibility policy. Points are
the official race/round points, not a report of successful profile-file writes.

## Discovery and consumption

List current outcomes and their official standings:

The [example SQL file](results-example.sql) includes these queries and scored lap
times in seconds.

```sql
SELECT r.result_id, r.track_name, r.completed_unix_ms,
       p.profile_id, p.driver_name, p.position, p.status, p.points
FROM current_results_v1 r
JOIN result_participants_v1 p USING (result_id)
ORDER BY r.completed_unix_ms, r.result_id, p.display_order;
```

For incremental consumption, remember the last processed sequence:

```sql
SELECT sequence, result_id, event, reason, created_unix_ms
FROM result_events_v1
WHERE sequence > :last_sequence
ORDER BY sequence;
```

For `published`, load `results_v1` and participants/laps by `result_id`, then
upsert in your own store. For `invalidated`, deactivate that ID and reverse its
effects in your own career/points model. Store your updates and cursor together
in your own transaction; after a crash, replaying events is harmless if updates
are keyed by result ID. Treat sequence as scoped to this database: a deleted or
replaced database requires a fresh import. Use a short read transaction when
reading events and their snapshots so concurrent writes cannot change the view
between queries. Ignore current-state flags when replaying historical events;
apply the events in order.

## Result files

The `results/` folder beside `rr.sqlite` mirrors the event feed for add-ons
that read files, such as a browser page given the data folder:

| File | Contents |
| --- | --- |
| `<result_id>.json` | The published snapshot, identical to `snapshot_json` |
| `<result_id>.invalidated.json` | `schema: 1`, `result_id`, `event: invalidated`, `reason`, `sequence`, `created_unix_ms` |

[Schemas](ADDONS.md#schemas) describe both files. A result is current while it
has no invalidation file. Replacements get new result IDs, so the order files
are read in does not matter; sort by
`completed_unix_ms` for race order. Each file is written atomically after its
event commits and is never rewritten or deleted. The game writes any missing
file when a race starts and again after each event, so a deleted file returns.
A failed write leaves the database authoritative, reports
`Result files not saved` where `Results not saved` appears and retries once per
second. Files from a deleted or replaced database stay until removed.

`result_laps_v1` supplies the immutable scored lap list. For additional pit,
consumable and traffic observations, join existing `laps` on both `session_id`
and `participant_id`, plus `lap_number` as needed. Observation writes can lag the
result commit or be unavailable after a storage failure. They can also be
deleted by rewind; the result's own lap snapshot remains complete and immutable.

## Publication and lifecycle

- Publish when every racer has finished or become DNF. In offline play, Confirm
  opens standings after watching the finish. Fast-forward opens them
  automatically. Retries preserve the original ID, timestamp and snapshot.
- Result and publication event commit together. Readers see complete snapshots.
  Reopening the game/database retains committed history and sequence numbers.
- Ending a race with another session queued publishes its current classification,
  with unfinished drivers marked DNF and no points.
- Abandoning an unfinished race has no completed outcome. Its lap observations
  can still exist; `sessions.closed` is not a completion indicator.
- Qualifying, Hotlap, practice, scripted/headless runs, replay playback,
  verification/import and external replay/checkpoint
  continuations do not publish official results in this version.
- Restarting before completion creates a new session ID. Repeating a completed
  single race retains the old result and creates an independent race.
- Repeating a saved season round invalidates its old result with reason `repeat`,
  even if the new attempt is abandoned. A completed replacement of the same
  season/round also invalidates any still-current previous outcome with reason
  `superseded` in the same transaction as the new publication. Other occurrences
  of the same track are unaffected.
- Live rewind retains the lap session ID and publishes only the eventual
  completed timeline. It closes once any human finishes or the session ends,
  so it never replaces a published result. Older databases can still contain
  invalidations with reason `rewind`.

Writes run on an independent background worker. Temporary database failures
retain pending operations in order and retry once per second. The diagnostic
HUD and results screen report `Results not saved`; racing and results navigation
continue. A successful retry clears the error. Shutdown drains pending work and
reports failures to the console. Uncommitted operations cannot survive a process
crash or permanent storage failure. SQLite transactions do not make separate
profile files and season saves part of one atomic transaction; the result feed
records official outcomes independently of those files' persistence.

This interface supplies outcomes for add-ons. Career mode and explicit per-lap
positions are separate features.
