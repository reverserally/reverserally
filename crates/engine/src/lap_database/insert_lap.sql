INSERT INTO laps (
    session_id, participant_id, profile_id, driver_name, controller, ai_skill,
    effective_skill, peak_skill, car_name, car_path, car_index, car_sha256, lap_number, lap_ticks,
    start_tick, end_tick, start_sample_tick, completed_unix_ms,
    start_tyre_condition_raw, end_tyre_condition_raw, start_damage_raw, end_damage_raw,
    start_fuel_raw, end_fuel_raw, start_servicing, end_servicing, in_lap, out_lap,
    pit_service_ticks, pit_stops, partial_lap, first_lap, traffic_fraction, traffic_samples, wet, weather_json, excursion_seconds,
    tyre_grip, water_grip, sector_ticks
) VALUES (
    :session, :participant, :profile, :name, :controller, :skill, :effective, :peak,
    :car, :path, :index, :hash, :number, :ticks, :start_tick, :end_tick, :sample_tick, :completed,
    :start_tyre, :end_tyre, :start_damage, :end_damage, :start_fuel, :end_fuel,
    :start_service, :end_service, :in_lap, :out_lap, :service_ticks, :pit_stops,
    :partial, :first, :traffic_fraction, :traffic_samples, :wet, :weather, :excursion_seconds,
    :tyre_grip, :water_grip, :sector_ticks
) ON CONFLICT(session_id, participant_id, lap_number) DO NOTHING
