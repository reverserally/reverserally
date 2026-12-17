-- Open the selected data directory's rr.sqlite read-only.
-- Official outcomes and captured driver identities:
SELECT r.result_id, r.session_id, r.track_name, r.direction,
       r.season_id, r.round_number, r.completed_unix_ms,
       p.participant_id, p.profile_id, p.driver_name, p.car_name,
       p.position, p.status, p.completed_laps,
       p.elapsed_ticks / 100.0 AS elapsed_seconds,
       p.best_lap_ticks / 100.0 AS best_lap_seconds,
       p.fastest_lap, p.points
FROM current_results_v1 r
JOIN result_participants_v1 p USING (result_id)
ORDER BY r.completed_unix_ms, r.result_id, p.display_order;

-- Replace 0 with the consumer's last committed event sequence.
SELECT sequence, result_id, event, reason, created_unix_ms
FROM result_events_v1 WHERE sequence > 0 ORDER BY sequence;

-- Snapshots remain available after invalidation.
SELECT result_id, participant_id, lap_number, lap_ticks / 100.0 AS seconds
FROM result_laps_v1 ORDER BY result_id, participant_id, lap_number;
