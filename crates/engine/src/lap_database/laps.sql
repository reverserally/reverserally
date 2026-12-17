CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY, started_unix_ms INTEGER NOT NULL,
    track_sha256 TEXT NOT NULL, track_name TEXT NOT NULL, mode TEXT NOT NULL,
    run_source TEXT NOT NULL, resumed INTEGER NOT NULL, context_json TEXT NOT NULL,
    rules_sha256 TEXT NOT NULL, closed INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS laps (
    id INTEGER PRIMARY KEY, session_id TEXT NOT NULL REFERENCES sessions(id),
    participant_id TEXT NOT NULL, profile_id TEXT, driver_name TEXT NOT NULL,
    controller TEXT NOT NULL, ai_skill INTEGER,
    effective_skill REAL CHECK(effective_skill IS NULL OR effective_skill BETWEEN 0 AND 200),
    peak_skill INTEGER CHECK(peak_skill IS NULL OR peak_skill BETWEEN 0 AND 200),
    car_name TEXT NOT NULL, car_path TEXT NOT NULL, car_index INTEGER NOT NULL,
    car_sha256 TEXT NOT NULL, lap_number INTEGER NOT NULL,
    lap_ticks INTEGER NOT NULL, start_tick INTEGER NOT NULL, end_tick INTEGER NOT NULL,
    start_sample_tick INTEGER NOT NULL,
    completed_unix_ms INTEGER NOT NULL,
    start_tyre_condition_raw INTEGER NOT NULL, end_tyre_condition_raw INTEGER NOT NULL,
    start_damage_raw INTEGER NOT NULL, end_damage_raw INTEGER NOT NULL,
    start_fuel_raw INTEGER NOT NULL, end_fuel_raw INTEGER NOT NULL,
    start_servicing INTEGER NOT NULL, end_servicing INTEGER NOT NULL,
    in_lap INTEGER NOT NULL, out_lap INTEGER NOT NULL,
    pit_service_ticks INTEGER NOT NULL, pit_stops INTEGER NOT NULL,
    partial_lap INTEGER NOT NULL, first_lap INTEGER NOT NULL,
    wet INTEGER NOT NULL, weather_json TEXT NOT NULL,
    traffic_fraction REAL CHECK(traffic_fraction IS NULL OR traffic_fraction BETWEEN 0 AND 1),
    traffic_samples INTEGER NOT NULL CHECK(traffic_samples >= 0),
    excursion_seconds INTEGER CHECK(excursion_seconds IS NULL OR excursion_seconds >= 0),
    tyre_grip REAL CHECK(tyre_grip IS NULL OR tyre_grip BETWEEN 0 AND 1),
    water_grip REAL CHECK(water_grip IS NULL OR water_grip BETWEEN 0 AND 1),
    sector_ticks TEXT CHECK(sector_ticks IS NULL OR json_valid(sector_ticks)),
    UNIQUE(session_id, participant_id, lap_number),
    CHECK(lap_number > 0 AND lap_ticks >= 0 AND end_tick >= start_tick)
);
CREATE INDEX IF NOT EXISTS sessions_track_mode ON sessions(track_sha256, mode);
CREATE INDEX IF NOT EXISTS laps_profile ON laps(profile_id);
CREATE TABLE IF NOT EXISTS lap_ghosts (lap_id INTEGER PRIMARY KEY REFERENCES laps(id) ON DELETE CASCADE, trajectory BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS meshes (sha256 TEXT PRIMARY KEY, mesh BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS car_meshes (car_sha256 TEXT PRIMARY KEY, mesh_sha256 TEXT NOT NULL REFERENCES meshes(sha256));
CREATE TABLE IF NOT EXISTS record_ghosts (track_sha256 TEXT PRIMARY KEY, lap_id INTEGER NOT NULL REFERENCES laps(id) ON DELETE CASCADE, record_json TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS laps_ghost_car ON laps(car_sha256,first_lap,lap_ticks);
CREATE INDEX IF NOT EXISTS laps_ghost_session ON laps(session_id,first_lap,end_tick);
