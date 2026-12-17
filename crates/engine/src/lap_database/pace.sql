SELECT CASE WHEN s.mode='calibration' THEN json_extract(s.context_json, '$.probe.kind') END,
   json_extract(s.context_json, '$.probe.exponent'),
   s.mode='race', s.id, s.track_sha256, s.started_unix_ms,
   CASE WHEN l.controller='ai' THEN l.effective_skill END,
   l.car_sha256, l.tyre_grip, l.water_grip,
   max(l.start_damage_raw, l.end_damage_raw) >= ?2, l.lap_ticks, l.traffic_fraction,
   l.sector_ticks, l.first_lap, l.in_lap OR l.pit_stops>0, l.out_lap
FROM laps l JOIN sessions s ON s.id=l.session_id
WHERE ((l.controller='human' AND l.profile_id=?1 AND s.id IN (
       SELECT r.id FROM sessions r
       WHERE r.mode IN ('race','qualifying','hotlap')
           AND r.run_source='interactive' AND EXISTS (
           SELECT 1 FROM laps h WHERE h.session_id=r.id
               AND h.profile_id=?1 AND h.controller='human')
       ORDER BY r.started_unix_ms DESC, r.id LIMIT 200))
    OR (l.controller='ai' AND l.effective_skill BETWEEN 0 AND 200 AND s.id IN (
       SELECT r.id FROM sessions r WHERE r.mode='calibration'
       ORDER BY r.started_unix_ms DESC, r.id LIMIT 500))
    OR (l.controller='ai' AND l.effective_skill BETWEEN 0 AND 200 AND s.id IN (
       SELECT r.id FROM sessions r WHERE r.mode='hotlap'
           AND r.run_source='interactive'
           AND json_extract(r.context_json, '$.physics.launch_options.calibration')=1
       ORDER BY r.started_unix_ms DESC, r.id LIMIT 200)))
  AND (l.first_lap=0 OR (l.controller='human' AND l.sector_ticks IS NOT NULL))
  AND l.partial_lap=0 AND l.lap_ticks>0
  AND (l.controller='human' OR (l.in_lap=0 AND l.out_lap=0 AND l.pit_stops=0))
ORDER BY s.started_unix_ms DESC, s.id, l.id LIMIT 200000
