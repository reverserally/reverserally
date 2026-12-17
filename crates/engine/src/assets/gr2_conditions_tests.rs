#[cfg(test)]
mod tests {
    use crate::assets::gr2::conditions::*;
    use crate::lighting::StartTime;
    use crate::weather::{Atmosphere, Mode, StartingWeather};
    use crate::{
        lighting::LightingChoice,
        settings::Game,
        weather::{Preset, WeatherChoice},
    };
    #[test]
    fn random_ignores_track_skies_and_uses_track_rain_probability() {
        use crate::weather::{Schedule, Variability};
        let mut configured = Game::default();
        configured.weather.mode = Mode::Random;
        configured.weather.rain_chance = 0;
        configured.weather.variability = Variability::High;
        configured.weather.set_preset(Preset::Foggy);
        for sky in [
            None,
            Some(Atmosphere::Clear),
            Some(Atmosphere::PartlyCloudy),
            Some(Atmosphere::Overcast),
            Some(Atmosphere::Foggy),
        ] {
            for use_track_weather in [false, true] {
                let mut game = configured.clone();
                game.use_track_weather = use_track_weather;
                game.apply_track_defaults(Defaults {
                    default_weather: sky,
                    ..Default::default()
                });
                assert_eq!(game.weather.resolve(0).atmosphere, None);
                assert_eq!(game.weather.rain_chance, 0);
            }
        }
        let defaults = Defaults {
            default_weather: Some(Atmosphere::Clear),
            rain_probability: Some(RainProbability::High),
            ..Default::default()
        };
        let mut game = configured.clone();
        game.apply_track_defaults(defaults);
        assert_eq!(game.weather.rain_chance, 60);
        assert_eq!(game.weather.resolve(0).atmosphere, None);
        // The track's probability is the chance of rain during the race.
        let weather = game.weather.resolve(0);
        let rainy = (0..200)
            .filter(|&seed| {
                let schedule = Schedule::new(seed, 3000, 10);
                (0..10).any(|stage| weather.sample(stage * 3000, 0., schedule).rain > 0.)
            })
            .count();
        assert!((rainy as f64 / 2. - 60.).abs() < 10., "{rainy}");
        game.use_track_weather = false;
        game.weather = configured.weather;
        game.apply_track_defaults(defaults);
        assert_eq!(game.weather, configured.weather);
    }

    fn evening_fog() -> Defaults {
        Defaults {
            use_gr1_objects: false,
            default_time_of_day: Some(StartTime::EVENING),
            default_weather: Some(Atmosphere::Foggy),
            rain_probability: Some(RainProbability::Medium),
        }
    }

    #[test]
    fn defaults_envelope_is_optional_bounded_and_encodes_numeric_time_and_rain_probability() {
        assert_eq!(Defaults::decode(&[]).unwrap(), Defaults::default());
        assert!(Defaults::default().encode().unwrap().is_empty());
        let bytes = evening_fog().encode().unwrap();
        assert_eq!(&bytes[..8], b"RRTRKEXT");
        assert_eq!(&bytes[8..12], &1u32.to_le_bytes());
        let expected = br#"{"default_time_of_day":1080,"default_weather":"foggy","rain_probability":"medium"}"#;
        assert_eq!(&bytes[12..16], &(expected.len() as u32).to_le_bytes());
        assert_eq!(&bytes[16..], expected);
        assert_eq!(Defaults::decode(&bytes).unwrap(), evening_fog());
        for end in 1..bytes.len() {
            assert!(Defaults::decode(&bytes[..end]).is_err());
        }
        for (offset, value) in [(0, 0), (8, 2), (12, 255)] {
            let mut invalid = bytes.clone();
            invalid[offset] = value;
            assert!(Defaults::decode(&invalid).is_err());
        }
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(Defaults::decode(&extra).is_err());
        for json in [
            br#"{"default_weather":"storm"}"#.as_slice(),
            br#"{"unrecognized":true}"#,
            br#"{"default_weather":"clear","default_weather":"foggy"}"#,
            br#"{"default_time_of_day":"evening"}"#,
            br#"{"default_time_of_day":1440}"#,
            br#"{"default_time_of_day":-1}"#,
            br#"{"default_time_of_day":12.5}"#,
            br#"{"rain_probability":"always"}"#,
            &[b' '; MAX_JSON + 1],
        ] {
            let mut invalid = MAGIC.to_vec();
            invalid.extend(1u32.to_le_bytes());
            invalid.extend((json.len() as u32).to_le_bytes());
            invalid.extend(json);
            assert!(Defaults::decode(&invalid).is_err());
        }
    }

    #[test]
    fn track_defaults_resolve_independently_and_missing_values_use_noon_and_clear() {
        let configured = Game {
            lighting: LightingChoice {
                start_time: StartTime::MORNING.into(),
                cycle_minutes: 45,
            },
            ..Default::default()
        };
        for use_time in [false, true] {
            for preset in [
                StartingWeather::Default,
                StartingWeather::Fixed(Preset::HeavyRain),
                StartingWeather::Random,
            ] {
                let mut game = configured.clone();
                game.use_track_time = use_time;
                game.weather.preset = preset;
                for defaults in [
                    evening_fog(),
                    Defaults::default(),
                    Defaults {
                        use_gr1_objects: false,
                        default_time_of_day: Some(StartTime::EVENING),
                        ..Defaults::default()
                    },
                    Defaults {
                        default_weather: Some(Atmosphere::Foggy),
                        ..Defaults::default()
                    },
                ] {
                    let mut game = game.clone();
                    game.apply_track_defaults(defaults);
                    assert_eq!(
                        game.lighting.start_time,
                        if use_time {
                            defaults
                                .default_time_of_day
                                .unwrap_or(StartTime::NOON)
                                .into()
                        } else {
                            StartTime::MORNING.into()
                        }
                    );
                    assert!(game.lighting.cycle_minutes > 0);
                    assert_eq!(game.lighting.cycle_minutes, 45);
                    assert_eq!(
                        game.weather.preset,
                        if preset == StartingWeather::Default {
                            StartingWeather::Fixed(
                                defaults.default_weather.unwrap_or_default().into(),
                            )
                        } else {
                            preset
                        }
                    );
                }
            }
        }
    }

    #[test]
    fn rain_probability_controls_random_starts_and_future_targets_without_changing_other_choices() {
        let configured = Game {
            weather: WeatherChoice {
                mode: Mode::Random,
                preset: StartingWeather::Fixed(Preset::HeavyRain),
                rain_chance: 45,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut counts = Vec::new();
        for (probability, percent) in [
            (RainProbability::None, 0),
            (RainProbability::Low, 10),
            (RainProbability::Medium, 30),
            (RainProbability::High, 60),
        ] {
            let defaults = Defaults {
                rain_probability: Some(probability),
                ..Default::default()
            };
            assert_eq!(
                Defaults::decode(&defaults.encode().unwrap()).unwrap(),
                defaults
            );
            let mut game = configured.clone();
            game.apply_track_defaults(defaults);
            assert_eq!(
                game.weather,
                WeatherChoice {
                    rain_chance: percent,
                    ..configured.weather
                }
            );
            // The track's probability is the chance of rain during the race.
            let weather = game.weather.resolve(0);
            let count = (0..1000)
                .filter(|&seed| {
                    let schedule = crate::weather::Schedule::new(seed, 3000, 10);
                    (0..10).any(|stage| weather.sample(stage * 3000, 0., schedule).rain > 0.)
                })
                .count();
            if percent == 0 {
                assert_eq!(count, 0);
            }
            assert!((count as f64 / 10. - f64::from(percent)).abs() < 5.);
            counts.push(count);
            game = configured.clone();
            game.use_track_weather = false;
            game.apply_track_defaults(defaults);
            assert_eq!(game.weather, configured.weather);
            for schedule in [Mode::Fixed, Mode::Scenario] {
                let mut fixed = configured.clone();
                fixed.weather.mode = schedule;
                let before = fixed.weather;
                fixed.apply_track_defaults(defaults);
                assert_eq!(fixed.weather, before);
            }
        }
        assert!(counts.windows(2).all(|p| p[0] < p[1]));
        let mut missing = configured.clone();
        missing.apply_track_defaults(Defaults::default());
        assert_eq!(missing.weather, configured.weather);
    }
}
