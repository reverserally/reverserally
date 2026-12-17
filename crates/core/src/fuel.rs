use crate::race::Session;

pub fn fuel_warnings(
    race: Option<&Session>,
    frame: &crate::bridge::Frame,
    fuel_use: u8,
    track_length: u32,
) -> Vec<bool> {
    // Samples can be almost a lap old. Reserve that lap as well as a full
    // pit-in lap and 10% margin, independently of the AI's pit-entry threshold.
    let per_lap = u64::from(fuel_use) * u64::from(track_length);
    let threshold = per_lap * 21 / 10;
    (0..frame.count)
        .map(|i| {
            let Some(session) = race else {
                return false;
            };
            let racer = &session.racers[i];
            let another_lap = if session.minutes.is_some() && session.final_lap_target.is_none() {
                true
            } else {
                racer
                    .target_laps
                    .saturating_sub(racer.lap_ticks.len() as u32)
                    > 1
            };
            !racer.ended()
                && session.finish_order.is_empty()
                && another_lap
                && u64::from(racer.fuel_sample.available) < threshold
        })
        .collect()
}
