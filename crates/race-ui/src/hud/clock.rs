//! Read-only race clock and lap labels.
use reverserally_core::race::Session;

pub fn time(ticks: u64) -> String {
    format!("{}.{:02}", ticks / 100, ticks % 100)
}

pub fn countdown(ticks: u64) -> String {
    let seconds = ticks.div_ceil(100);
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

pub fn session_countdown(race: &Session) -> Option<String> {
    if race.qualifying && race.minutes.is_some() {
        race.time_remaining()
    } else if !race.complete() {
        race.finish_time_remaining()
            .or_else(|| race.time_remaining())
    } else {
        race.time_remaining()
    }
    .map(countdown)
}

pub fn progress(race: &Session) -> String {
    if race.qualifying {
        return if race.minutes.is_some() {
            "Qualifying".into()
        } else if race.leader_laps() == 0 {
            "Quali out lap".into()
        } else {
            format!(
                "Quali {}/{}",
                race.leader_laps().min(race.target_laps - 1),
                race.target_laps - 1
            )
        };
    }
    if race.minutes.is_some() {
        let current = race.leader_laps().saturating_add(1);
        // The HUD counts the current lap; native finish targets count completed
        // laps. Translate the frozen native target into the same display basis.
        let target = race
            .final_lap_target
            .map(|laps| laps.saturating_add(1))
            .unwrap_or_else(|| current.saturating_add(2));
        format!("{}/{target}", current.min(target))
    } else {
        format!(
            "{}/{}",
            (race.leader_laps() + 1).min(race.target_laps),
            race.target_laps
        )
    }
}

pub fn distance_progress(race: &Session) -> String {
    race.kilometer_distance
        .as_ref()
        .map_or_else(String::new, |distance| {
            format!(
                "{:.1}/{:.1}km",
                f64::from(race.leader_laps()) * f64::from(distance.lap_meters) / 1000.,
                f64::from(race.target_laps) * f64::from(distance.lap_meters) / 1000.
            )
        })
}
