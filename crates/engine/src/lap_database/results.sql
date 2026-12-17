CREATE TABLE IF NOT EXISTS session_results (
    result_id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL,
    snapshot_json TEXT NOT NULL CHECK(json_valid(snapshot_json))
);
CREATE INDEX IF NOT EXISTS results_session ON session_results(session_id);
CREATE INDEX IF NOT EXISTS results_round ON session_results(json_extract(snapshot_json,'$.season.id'),json_extract(snapshot_json,'$.season.round_number'));
CREATE TABLE IF NOT EXISTS result_events (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    result_id TEXT NOT NULL,
    event TEXT NOT NULL CHECK(event IN ('published','invalidated')),
    reason TEXT,
    created_unix_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS events_result ON result_events(result_id,sequence);
CREATE VIEW IF NOT EXISTS result_events_v1 AS
SELECT sequence,result_id,event,reason,created_unix_ms FROM result_events;
CREATE VIEW IF NOT EXISTS results_v1 AS
SELECT r.result_id,r.session_id,
    json_extract(snapshot_json,'$.schema') AS schema_version,
    json_extract(snapshot_json,'$.completed_unix_ms') AS completed_unix_ms,
    json_extract(snapshot_json,'$.session_type') AS session_type,
    json_extract(snapshot_json,'$.run_source') AS run_source,
    json_extract(snapshot_json,'$.track.sha256') AS track_sha256,
    json_extract(snapshot_json,'$.track.name') AS track_name,
    json_extract(snapshot_json,'$.direction') AS direction,
    json_extract(snapshot_json,'$.season.id') AS season_id,
    json_extract(snapshot_json,'$.season.round_number') AS round_number,
    json_extract(snapshot_json,'$.profile_statistics_eligible') AS profile_statistics_eligible,
    json_extract(snapshot_json,'$.rewind_used') AS rewind_used,
    json_extract(snapshot_json,'$.distance') AS distance_json,
    json_extract(snapshot_json,'$.rules') AS rules_json,
    snapshot_json,
    (SELECT event='published' FROM result_events e WHERE e.result_id=r.result_id ORDER BY sequence DESC LIMIT 1) AS is_current
FROM session_results r;
CREATE VIEW IF NOT EXISTS current_results_v1 AS
SELECT * FROM results_v1 WHERE is_current=1;
CREATE VIEW IF NOT EXISTS result_participants_v1 AS
SELECT r.result_id,r.session_id,r.is_current,
    json_extract(p.value,'$.participant_id') AS participant_id,
    json_extract(p.value,'$.profile_id') AS profile_id,
    json_extract(p.value,'$.name') AS driver_name,
    json_extract(p.value,'$.controller') AS controller,
    json_extract(p.value,'$.car.name') AS car_name,
    json_extract(p.value,'$.car.sha256') AS car_sha256,
    json_extract(p.value,'$.car.index') AS car_index,
    json_extract(p.value,'$.position') AS position,
    json_extract(p.value,'$.status') AS status,
    json_extract(p.value,'$.completed_laps') AS completed_laps,
    json_extract(p.value,'$.elapsed_ticks') AS elapsed_ticks,
    json_extract(p.value,'$.best_lap_ticks') AS best_lap_ticks,
    json_extract(p.value,'$.fastest_lap') AS fastest_lap,
    json_extract(p.value,'$.position_points') AS position_points,
    json_extract(p.value,'$.fastest_lap_points') AS fastest_lap_points,
    json_extract(p.value,'$.points') AS points,
    json_extract(p.value,'$.display_order') AS display_order
FROM results_v1 r,json_each(r.snapshot_json,'$.participants') p;
CREATE VIEW IF NOT EXISTS result_laps_v1 AS
SELECT r.result_id,r.session_id,r.is_current,
    json_extract(p.value,'$.participant_id') AS participant_id,
    CAST(l.key AS INTEGER)+1 AS lap_number,l.value AS lap_ticks
FROM results_v1 r,json_each(r.snapshot_json,'$.participants') p,json_each(p.value,'$.lap_ticks') l;
