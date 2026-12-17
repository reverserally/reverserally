fn stage_gate(
    session: &mut Session,
    releases: &[u64],
    slot: usize,
    tick: u64,
    from: Point,
    to: Point,
) {
    let mut before = frame(releases.len());
    for (i, &release) in releases.iter().enumerate() {
        before.released_at[i] = (release < tick).then_some(release);
    }
    let mut after = before;
    before.cars[slot].values[0] = from[0];
    before.cars[slot].values[2] = from[1];
    after.cars[slot].values[0] = to[0];
    after.cars[slot].values[2] = to[1];
    session.observe(tick, &before, &after);
    session.validate(&session.ids).unwrap();
}

fn stage_lap(session: &mut Session, releases: &[u64], slot: usize, tick: u64) {
    stage_gate(session, releases, slot, tick - 2, [5., 9.], [5., 11.]);
    stage_gate(session, releases, slot, tick - 1, [11., 5.], [9., 5.]);
    stage_gate(session, releases, slot, tick, [5., 1.], [5., 3.]);
}

#[test]
fn rally_later_starter_wins_by_elapsed_time_and_recording_restores_release_offset() {
    let mut race = fixed(2, 1, false);
    race.rally = true;
    race.racers[1].schedule_stage_start(1000);
    stage_lap(&mut race, &[0, 1000], 0, 900);
    assert_eq!(race.finish_order, [0]);
    assert!(!race.complete());
    let previous = Some(race.clone());
    stage_lap(&mut race, &[0, 1000], 1, 1800);
    assert_eq!(race.finish_order, [1, 0]);
    assert!(race.complete());
    let result = race.classification(&Default::default(), None);
    assert_eq!(result[0].elapsed_ticks, 900);
    assert_eq!(result[1].elapsed_ticks, 800);
    assert!(result.iter().all(|r| !r.fastest_lap
        && r.fastest_lap_points == 0
        && r.position_points == 0
        && r.points == 0));
    let value = Some(race.clone());
    let history = recording::history(&value).unwrap();
    for previous in [None, previous] {
        let restored = recording::restore(
            recording::capture(&value).unwrap(),
            previous,
            &history,
            &race.ids,
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(restored).unwrap(),
            serde_json::to_value(&value).unwrap()
        );
    }
    let mut invalid = race.clone();
    invalid.finish_order.reverse();
    assert!(invalid.validate(&invalid.ids).is_err());
}

#[test]
fn rally_multilap_counts_total_distance_and_does_not_flag_lapped_drivers() {
    let mut race = fixed(2, 2, false);
    race.rally = true;
    stage_lap(&mut race, &[0, 1000], 0, 200);
    stage_lap(&mut race, &[0, 1000], 0, 600);
    stage_lap(&mut race, &[0, 1000], 1, 1100);
    assert!(!race.racers[1].ended());
    assert!(race.winner_finish_tick.is_none());
    assert!(race.finish_time_remaining().is_none());
    stage_lap(&mut race, &[0, 1000], 1, 1700);
    assert!(race.complete());
    assert_eq!(race.finish_order, [0, 1]);
    assert_eq!(race.racers[1].best_lap(), Some(100));
    assert_eq!(race.racers[1].stage_ticks(), 700);
    assert_eq!(race.racers[1].lap_ticks.len(), 2);
}

#[test]
fn rally_retirement_deadline_belongs_to_each_driver_and_accepts_final_tick_crossing() {
    let mut race = fixed(3, 1, false);
    race.rally = true;
    stage_lap(&mut race, &[0, 1000, 2000], 0, 100);
    stage_gate(&mut race, &[0, 1000, 2000], 1, 6200, [0., 0.], [0., 0.]);
    assert!(race.racers.iter().all(|r| !r.dnf));
    let deadline = 1000 + RALLY_LAP_LIMIT_TICKS;
    stage_lap(&mut race, &[0, 1000, 2000], 1, deadline);
    assert!(!race.racers[1].dnf);
    stage_gate(
        &mut race,
        &[0, 1000, 2000],
        2,
        2000 + RALLY_LAP_LIMIT_TICKS,
        [0., 0.],
        [0., 0.],
    );
    assert!(race.racers[2].dnf && race.complete());
    assert_eq!(race.racers[2].stage_ticks(), RALLY_LAP_LIMIT_TICKS);
}

#[test]
fn staggered_qualifying_uses_individual_expiry_and_best_laps() {
    let mut race = fixed(2, 2, false);
    race.enable_qualifying();
    race.staggered_qualifying = true;
    race.minutes = Some(1);
    for (i, r) in race.racers.iter_mut().enumerate() {
        r.target_laps = 0;
        r.schedule_stage_start(i as u64 * 1000);
    }
    stage_lap(&mut race, &[0, 1000], 0, 200);
    stage_lap(&mut race, &[0, 1000], 1, 1200);
    stage_gate(&mut race, &[0, 1000], 0, 6000, [0., 0.], [0., 0.]);
    assert_eq!(race.racers[0].target_laps, 2);
    assert_eq!(race.racers[1].target_laps, 0);
    stage_lap(&mut race, &[0, 1000], 0, 6500);
    assert!(race.racers[0].ended());
    assert!(!race.racers[1].ended());
    stage_lap(&mut race, &[0, 1000], 1, 7100);
    assert!(race.complete());
    assert_eq!(race.finish_order, [1, 0]);
    assert!(race.qualifying_finish_tick.is_none());
    race.validate(&race.ids).unwrap();
}

