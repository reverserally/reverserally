SELECT l.lap_ticks, l.driver_name, l.completed_unix_ms, l.car_name,
   (SELECT p.value FROM json_each(s.context_json, '$.physics.roster') p
    WHERE json_extract(p.value, '$.id')=l.participant_id LIMIT 1), l.id,
   {mesh}
FROM laps l JOIN sessions s ON s.id=l.session_id
WHERE s.track_sha256=?1 AND s.mode IN ('race','hotlap','qualifying') AND s.run_source='interactive'
  AND json_extract(s.context_json, '$.physics.launch_options.reverse_track')=?2
  AND s.resumed=0 AND l.lap_number>=2 AND l.first_lap=0
  AND l.partial_lap=0 AND l.lap_ticks>0
  AND (l.controller!='ai' OR l.peak_skill<=100)
ORDER BY l.lap_ticks, l.completed_unix_ms, l.id LIMIT 7
