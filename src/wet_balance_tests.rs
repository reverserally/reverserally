use reverserally_game::{
    assets::{car, track::Track},
    physics::{
        step,
        world::{Participant, Settings, World},
    },
};

fn test_world(count: usize) -> World {
    let track = Track::decode(include_bytes!("../assets/tracks/RR/DerryringOvl.trk")).unwrap();
    let car = car::decode_pack(include_bytes!("../assets/cars/RR/ReverseRally.car"))
        .unwrap()
        .remove(0);
    let roster = (0..count)
        .map(|i| Participant {
            id: reverserally_game::physics::world::IDS[i].into(),
            car: car.clone(),
            skill: Some(100),
        })
        .collect::<Vec<_>>();
    World::construct(
        &track,
        &roster,
        17,
        Settings::default(),
        0,
        Some(100),
        count > 6,
    )
    .unwrap()
}

// Actual 100 Hz AI traffic, rain followed by a dry break. No wall-clock or
// rendering performance claims.
#[test]
fn fixed_step_wet_field_and_rain_stopping() {
    let mut heavy_deficits = Vec::new();
    for count in [1, 6, 24] {
        let mut w = test_world(count);
        w.weather.rain = reverserally_game::weather::Rain::Heavy;
        w.wetness = 0.8;
        w.settings.tyre_wear = 5;
        // Isolate wet-compound wear; crew replacements would increase condition
        // mid-lap and automatically fit dries once the forecast clears.
        w.pits.clear();
        w.laps = 100;
        for tyre in &mut w.tyres {
            tyre.wet = true;
        }
        let track = reverserally_game::assets::visual::TrackView::geometry(
            &Track::decode(include_bytes!("../assets/tracks/RR/DerryringOvl.trk")).unwrap(),
        );
        let point = |car: &reverserally_game::physics::records::Vehicle| {
            let p = car.state.vec(0x58);
            [f64::from(p[0]), f64::from(p[2])]
        };
        let mut races = w
            .cars
            .iter()
            .map(|car| crate::race::Race::new(&track, 100, point(car), 65535).unwrap())
            .collect::<Vec<_>>();
        let lapped = |races: &[crate::race::Race]| races.iter().any(|r| !r.lap_ticks.is_empty());
        let mut reached_drying_cap = false;
        for tick in 1..=36000 {
            if tick == 6001 {
                w.weather.rain = reverserally_game::weather::Rain::None;
                w.weather.atmosphere = Some(reverserally_game::weather::Atmosphere::Clear);
            }
            let before = w.cars.iter().map(point).collect::<Vec<_>>();
            step::advance(&mut w, &vec![[false; 4]; count]).unwrap();
            for (slot, race) in races.iter_mut().enumerate() {
                race.observe(tick, before[slot], point(&w.cars[slot]));
            }
            if tick % 1000 == 0 {
                let deficits = (0..reverserally_game::local_water::MAX_CELLS)
                    .filter(|&i| w.local_water.threshold(i) > 0.)
                    .map(|i| {
                        (w.local_water.threshold(i) - w.local_water.rain)
                            .max(0.)
                            .min(f64::from(
                                w.wetness.min(reverserally_game::local_water::MAX_DRYING),
                            ))
                    })
                    .collect::<Vec<_>>();
                let max_deficit = deficits.iter().copied().fold(0., f64::max);
                if tick > 6000 && w.wetness >= 0.3 && max_deficit > 0.2999 {
                    reached_drying_cap = true;
                }
                if tick == 6000 {
                    let mean_deficit = deficits.iter().sum::<f64>() / deficits.len().max(1) as f64;
                    heavy_deficits.push((count, mean_deficit));
                }
                // Both outcomes stay settled once reached.
                if reached_drying_cap && lapped(&races) {
                    break;
                }
            }
        }
        assert!(
            reached_drying_cap,
            "{count}-car dry break must reach the 30-point cap"
        );
        assert!(lapped(&races), "{count}-car run must complete laps");
    }
    for (count, deficit) in heavy_deficits {
        assert!(
            deficit > if count == 1 { 0.001 } else { 0.02 } && deficit < 0.25,
            "Heavy rain must retain a partial visited line under {count}-car traffic: {deficit}"
        );
    }
}
