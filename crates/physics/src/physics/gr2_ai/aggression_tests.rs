use super::{
    aggression::{self, Rating},
    passing_tests::{pose, straight},
    *,
};
use crate::physics::{recovery, step};

fn rate(world: &mut World, rating: u8) -> Rating {
    let rating = Rating::new(rating).unwrap();
    world.gr2_ai.as_mut().unwrap().drivers[0].aggression = rating;
    rating
}

/// Combined half-lengths and half-widths as traffic guidance measures them.
fn extent(world: &World) -> [f32; 2] {
    [
        world.cars[0].param(0x10) + world.cars[1].param(0x10) + 0.15,
        world.cars[0].param(0x18) + world.cars[1].param(0x18) + 0.6,
    ]
}

/// The AI follows the human with `gap` metres between nose and tail.
fn following(rating: u8, gap: f32, speeds: [f32; 2]) -> World {
    let mut world = straight(Planning::Full, 0.);
    let [_, length] = extent(&world);
    pose(&mut world, 0, 90., 0., speeds[0]);
    pose(&mut world, 1, 90. + length + gap, 0., speeds[1]);
    world.gr2_ai.as_mut().unwrap().drivers[0].free_speed = speeds[0];
    rate(&mut world, rating);
    world
}

#[test]
fn aggression_a_timid_driver_waits_for_a_real_pace_advantage_before_attacking() {
    let target = |rating, advantage: f32| {
        let world = following(rating, 1.5, [40. + advantage, 40.]);
        traffic::guide(&world.cars[0], 0, &world, true, true).target
    };
    for rating in [5, 10] {
        assert_eq!(target(rating, 0.5), Some(1), "rating {rating}");
    }
    assert_eq!(target(1, 0.5), None);
    assert_eq!(target(1, 2.), Some(1));
}

#[test]
fn aggression_sets_the_lift_and_the_room_kept_behind_a_car_in_the_way() {
    let mut caps = Vec::new();
    for rating in [1, 5, 10] {
        let mut world = following(rating, 2., [50., 30.]);
        let rating = rate(&mut world, rating);
        caps.push(traffic::guide(&world.cars[0], 0, &world, false, true).speed);
        step::advance(&mut world, &[[false; 4]; 2]).unwrap();
        let d = &world.gr2_ai.as_ref().unwrap().drivers[0];
        assert!(d.free_speed > 50., "{d:?}");
        // The slower car's cap is far below the road speed, so the lift binds.
        assert!(
            (d.target_speed / d.free_speed - rating.lift()).abs() < 1e-5,
            "rating {rating:?}: {} of {}",
            d.target_speed,
            d.free_speed
        );
    }
    // Two metres is inside the timid driver's reserve; bolder ones close up.
    assert!((caps[0] - 30.).abs() < 0.01, "{caps:?}");
    assert!((caps[1] - 32.).abs() < 0.05, "{caps:?}");
    assert!(caps[2] > caps[1] + 1., "{caps:?}");
}

#[test]
fn aggression_decides_how_early_a_leader_leaves_room_to_a_claimant() {
    let conceding = |rating, gap: f32| {
        let mut world = straight(Planning::Full, 0.);
        let [width, length] = extent(&world);
        // The leader sits just toward the claimant, whose side its lane is not on.
        pose(&mut world, 0, 100., 0.2, 40.);
        pose(&mut world, 1, 100. - length - gap, 0.2 + width * 0.6, 41.);
        rate(&mut world, rating);
        traffic::guide(&world.cars[0], 0, &world, false, true).active
    };
    for (gap, expected) in [
        (0.3, [true, true, true]),
        (1., [true, true, false]),
        (2.5, [true, false, false]),
    ] {
        assert_eq!(
            [1, 5, 10].map(|rating| conceding(rating, gap)),
            expected,
            "gap {gap}"
        );
    }
}

#[test]
fn aggression_values_a_completed_pass_more_in_the_same_forecast() {
    let scores = [1, 5, 10].map(|rating| {
        let mut world = following(rating, 1.5, [30., 24.]);
        world.gr2_ai.as_mut().unwrap().drivers[0].traffic_target = Some(1);
        let inspection = planner::inspect(&world, 0);
        let choice = &inspection["choices"][0];
        assert_eq!(choice["traffic"], true, "{inspection}");
        assert_eq!(choice["target"], 1, "{inspection}");
        choice["score"].as_f64().unwrap()
    });
    // Score units depend on the car. Only the rating changes across these forecasts.
    assert!(scores[2] > scores[1] && scores[1] > scores[0], "{scores:?}");
}

#[test]
fn aggression_is_roster_state_kept_by_checkpoints_and_recovery() {
    let mut world = straight(Planning::Full, 0.);
    assert!(aggression::configure(&mut world, &[8]).is_err());
    for invalid in [0, 11] {
        assert!(aggression::configure(&mut world, &[invalid, 5]).is_err());
    }
    aggression::configure(&mut world, &[8, 3]).unwrap();
    let ai = world.gr2_ai.as_ref().unwrap();
    // The human slot keeps the default whatever its roster entry says.
    assert_eq!(
        ai.drivers
            .iter()
            .map(|d| d.aggression.get())
            .collect::<Vec<_>>(),
        [8, 5]
    );
    let bytes = ai.state_bytes();
    let mut restored = ai.without_plans();
    restored.drivers[0].traffic_lane = 1.;
    restored.restore(&bytes).unwrap();
    assert_eq!(restored.drivers, ai.drivers);
    restored.drivers[0].aggression = Rating::new(7).unwrap();
    assert!(format!("{:#}", restored.restore(&bytes).unwrap_err()).contains("aggression differs"));
    let mut restored = ai.without_plans();
    // The rating is one saved byte per driver.
    let mut other = world.clone();
    aggression::configure(&mut other, &[3, 3]).unwrap();
    let other = other.gr2_ai.as_ref().unwrap().state_bytes();
    let differing: Vec<_> = (0..bytes.len()).filter(|&i| bytes[i] != other[i]).collect();
    let [rating] = differing[..] else {
        panic!("{differing:?}")
    };
    assert_eq!([bytes[rating], other[rating]], [8, 3]);
    for invalid in [0, 11] {
        let mut changed = bytes.clone();
        changed[rating] = invalid;
        assert!(
            format!("{:#}", restored.restore(&changed).unwrap_err()).contains("1..10"),
            "rating {invalid}"
        );
    }
    recovery::recover(&mut world, &[0]).unwrap();
    assert_eq!(
        world.gr2_ai.as_ref().unwrap().drivers[0].aggression.get(),
        8
    );
}
