//! Track distance and classification text for race presentation.
use reverserally_core::race::Session;
use reverserally_engine::assets::visual::TrackView;

pub fn short(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        value.into()
    } else {
        format!("{}...", value.chars().take(limit - 3).collect::<String>())
    }
}
pub fn distance(race: &Session, track: &TrackView) -> String {
    let meters = Some(u64::from(track.lap_length_meters)).filter(|m| *m > 0);
    match meters {
        Some(meters) if race.minutes.is_none() || race.final_lap_target.is_some() => {
            let laps = race.final_lap_target.unwrap_or(race.target_laps);
            format!(
                "{} / {:.3} km",
                race.distance_label(),
                meters as f64 * f64::from(laps) / 1000.
            )
        }
        Some(meters) => format!(
            "{} / {:.3} km per lap",
            race.distance_label(),
            meters as f64 / 1000.
        ),
        None => race.distance_label(),
    }
}

/// Full laps behind at the winner's finish, excluding the ordinary unfinished lap.
pub fn performance(race: &Session, track: &TrackView, i: usize) -> String {
    let Some(&winner) = race.finish_order.first() else {
        return "DNF".into();
    };
    if !race.finish_order.contains(&i) {
        return "DNF".into();
    }
    let leader = &race.racers[winner];
    if race.rally {
        let racer = &race.racers[i];
        return reverserally_core::race::format_ticks(racer.stage_ticks() + racer.penalty_ticks());
    }
    if i == winner {
        let meters = Some(f64::from(track.lap_length_meters)).filter(|m| *m > 0.);
        return meters.filter(|_| leader.elapsed_ticks > 0).map_or_else(
            || "- kph".into(),
            |m| {
                format!(
                    "{:.2} kph",
                    m * leader.lap_ticks.len() as f64 * 360. / leader.elapsed_ticks as f64
                )
            },
        );
    }
    let racer = &race.racers[i];
    // Time penalties can classify the first car to take the flag lower.
    let flag = race.winner_finish_tick.unwrap_or(leader.elapsed_ticks);
    let laps_at_finish = racer
        .events
        .iter()
        .filter(|e| e.tick <= flag)
        .map(|e| e.completed_laps)
        .max()
        .unwrap_or(0);
    let deficit = (leader.lap_ticks.len() as u32).saturating_sub(laps_at_finish + 1);
    if deficit > 0 {
        format!("+{deficit} {}", if deficit == 1 { "lap" } else { "laps" })
    } else {
        format!(
            "+{:.2}s",
            (racer.elapsed_ticks + racer.penalty_ticks())
                .saturating_sub(leader.elapsed_ticks + leader.penalty_ticks()) as f64
                / 100.
        )
    }
}

/// The time missed checkpoints added to a result, if any. The browser
/// build has no missed-checkpoint rule, so only the native results use it.
#[cfg(not(feature = "wasm-spike"))]
pub fn penalty(race: &Session, i: usize) -> Option<String> {
    let ticks = race.racers[i].penalty_ticks();
    (ticks > 0).then(|| format!("+{}s penalty", ticks / 100))
}
