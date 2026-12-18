//! Cross-layer physics tests that exercise recording::Schema, session::Session
//! and settings::GameSettings alongside reverserally-physics.
#![cfg(test)]

pub(crate) fn tyres_world(count: usize) -> crate::physics::world::World {
    pits_tests::world(count)
}

mod bollards_tests {
    fn heading_delta(a: &Vehicle, b: &Vehicle) -> f32 {
        let a = a.basis(2);
        let b = b.basis(2);
        (a[0] * b[2] - a[2] * b[0])
            .atan2(a[0] * b[0] + a[2] * b[2])
            .abs()
    }

    use crate::assets::{car, track::Track};
    use crate::physics::{
        bollards::{KIND, support, update},
        persistence,
        records::{ObjectRecord, Vehicle},
        step,
        world::{Participant, World},
    };
    fn world(count: usize) -> World {
        let mut track =
            Track::decode(include_bytes!("../../../assets/tracks/RR/kaward.trk")).unwrap();
        track.heights.fill(0);
        track.land.fill(1);
        let car = car::decode_pack(include_bytes!("../../../assets/cars/RR/ReverseRally.car"))
            .unwrap()
            .remove(0);
        let participants = (0..count)
            .map(|i| Participant {
                id: crate::physics::world::IDS[i].into(),
                car: car.clone(),
                skill: None,
            })
            .collect::<Vec<_>>();
        let mut w =
            World::construct(&track, &participants, 0, Default::default(), 0, None, false).unwrap();
        let mut o = ObjectRecord::default();
        o.raw[0] = KIND;
        o.set_vec(4, [100., 0., 100.]);
        o.set_vec(16, [0., 0., 1.]);
        let mut objects = vec![ObjectRecord::default(); 6];
        objects.push(o);
        w.objects = objects.into();
        for v in &mut w.cars {
            v.state.set_vec(0x58, [100., v.param(0x14), 100.]);
            v.state.set_vec(0x7c, [1., 0., 0.]);
            v.state.set_vec(0x88, [0., 1., 0.]);
            v.state.set_vec(0x94, [0., 0., 1.]);
            v.state.set_vec(0x64, [0., 0., 30.]);
            v.state.set_vec(0x70, [0.; 3]);
            v.state.set(0xa0, 30.);
        }
        w
    }

    #[test]
    fn bollards_hold_under_stopped_cars_then_spring_back_and_restore_exactly() {
        let mut w = world(2);
        let template = w.clone();
        update(&mut w);
        assert!(w.objects[6].get(36) > 0. && w.objects[6].get(36) < 0.3);
        for v in &mut w.cars {
            v.state.set_vec(0x64, [0.; 3]);
        }
        for _ in 0..100 {
            update(&mut w);
        }
        assert!((w.objects[6].get(36) - 1.48).abs() < 0.001);
        w.cars[0].state.set_vec(0x58, [110., 1., 100.]);
        update(&mut w);
        assert!(
            (w.objects[6].get(36) - 1.48).abs() < 0.001,
            "second car still covers the root"
        );
        w.cars[1].state.set_vec(0x58, [110., 1., 100.]);
        update(&mut w);
        assert!(w.objects[6].get(36) > 1.4 && w.objects[6].get(36) < 1.48);
        let mut restored = persistence::restore(&template, persistence::capture(&w)).unwrap();
        let schema = crate::recording::Schema::new(&template);
        let image = schema.capture(&w, &serde_json::Value::Null).unwrap();
        let (mut recorded, _) = schema.restore_world(&template, &image, false).unwrap();
        for _ in 0..250 {
            update(&mut w);
            update(&mut restored);
            update(&mut recorded);
            assert_eq!(w.objects[6], restored.objects[6]);
            assert_eq!(w.objects[6], recorded.objects[6]);
        }
        assert_eq!(w.objects[6].get(36), 0.);
        assert_eq!(w.objects[6].vec(4), template.objects[6].vec(4));
    }

    #[test]
    fn bollard_lift_unloads_the_wheel_changes_turning_and_restores_exactly() {
        let mut w = world(1);
        w.objects[6].set_vec(4, [100. + w.cars[0].wheel(0)[0], 0., 106.]);
        let template = w.clone();
        let mut clear = w.clone();
        clear.objects[6].raw[0] = 0;
        let mut saved = None;
        let mut recorded = None;
        let mut unloaded_ticks = 0;
        let mut reduced_load_ticks = 0;
        let mut heading_difference = 0f32;
        for tick in 0..120 {
            let input = [[true, false, tick >= 18, false]];
            step::advance(&mut w, &input).unwrap();
            step::advance(&mut clear, &input).unwrap();
            if let Some(restored) = &mut saved {
                step::advance(restored, &input).unwrap();
                crate::assert_same_fields!(w, restored);
            }
            if let Some(restored) = &mut recorded {
                step::advance(restored, &input).unwrap();
                crate::assert_same_fields!(w, restored);
            }
            if w.bollard_wheels[0] & 1 != 0 {
                unloaded_ticks += 1;
                let car = &w.cars[0];
                let mut supported = car.clone();
                supported.state.set(0xa4, 1.);
                support(&mut supported, &mut 1);
                reduced_load_ticks += usize::from(supported.state.get(0xa4) < 0.75);
                if saved.is_none() {
                    saved =
                        Some(persistence::restore(&template, persistence::capture(&w)).unwrap());
                    let schema = crate::recording::Schema::new(&template);
                    let image = schema.capture(&w, &serde_json::Value::Null).unwrap();
                    recorded = Some(schema.restore_world(&template, &image, false).unwrap().0);
                }
            }
            heading_difference = heading_difference.max(heading_delta(&w.cars[0], &clear.cars[0]));
        }
        println!(
            "unloaded ticks={unloaded_ticks}, heading difference={:.3} degrees",
            heading_difference.to_degrees()
        );
        assert!(unloaded_ticks >= 5);
        assert!(reduced_load_ticks >= 3);
        assert!(heading_difference.to_degrees() > 0.25);
        assert_eq!(
            w.bollard_wheels[0], 0,
            "wheel must regain normal grip after settling"
        );
    }
}

mod pits_tests {
    use crate::assets::{car, track::Track};
    use crate::physics::{
        persistence,
        pit_traffic::PitTraffic,
        pits::{owner, update, work},
        world::{Participant, World},
    };
    use crate::physics::{records::Vehicle, world::Settings};
    use serde_json::Value;
    pub(crate) fn world(count: usize) -> World {
        let track = Track::decode(include_bytes!("../../../assets/tracks/RR/kaward.trk")).unwrap();
        let car = car::decode_pack(include_bytes!("../../../assets/cars/RR/ReverseRally.car"))
            .unwrap()
            .remove(0);
        let roster = (0..count)
            .map(|i| Participant {
                id: crate::physics::world::IDS[i].into(),
                car: car.clone(),
                skill: None,
            })
            .collect::<Vec<_>>();
        let mut w = World::construct(
            &track,
            &roster,
            17,
            Settings::default(),
            0,
            Some(10),
            count > 6,
        )
        .unwrap();
        w.leader_lap = 0;
        w
    }

    #[test]
    fn manual_pit_choice_restores_partial_holds_and_reopens_completed_wheels() {
        for extended in [false, true] {
            let mut w = world(1);
            w.pits.truncate(1);
            w.wetness = 0.2;
            w.cars[0].state.set_vec(0x58, w.pits[0].vec(0x16c));
            w.cars[0].state.set(0xa0, 0.);
            w.cars[0].state.set_vec(0x64, [0.; 3]);
            if extended {
                let mut traffic = PitTraffic::for_track(1, &w.pits, &w.ai_pit);
                traffic.targets[0] = Some(0);
                traffic.allocated_at[0] = Some(0);
                w.pit_traffic = Some(traffic);
            }
            let tick = |w: &mut World, input| {
                let mut cars = std::mem::take(&mut w.cars);
                update(&mut cars, w, &[input]).unwrap();
                w.cars = cars;
            };
            tick(&mut w, [false; 4]);
            // Fresh dries skip the automatic wheel service, but a wet request must reopen it.
            assert!(!w.tyres[0].service_wet);
            for _ in 0..57 {
                tick(&mut w, [false, false, false, true]);
            }
            assert_eq!(w.tyres[0].hold, 57);
            let mut restored = persistence::restore(&w, persistence::capture(&w)).unwrap();
            let schema = crate::recording::Schema::new(&w);
            let image = schema.capture(&w, &Value::Null).unwrap();
            let (mut recorded, _) = schema.restore_world(&w, &image, false).unwrap();
            for _ in 57..100 {
                for world in [&mut w, &mut restored, &mut recorded] {
                    tick(world, [false, false, false, true]);
                }
                crate::assert_same_fields!(w, restored);
                crate::assert_same_fields!(w, recorded);
            }
            assert!(w.tyres[0].service_wet && !w.tyres[0].wet);
            let mut crew = w.pit_traffic.as_ref().map_or_else(
                || w.pits[0].clone(),
                |t| t.services[0].as_ref().unwrap().record.clone(),
            );
            assert!(crew.raw[3..7].iter().all(|&counter| counter < 255));
            crew.raw[3..7].fill(251);
            let mut car = w.cars[0].clone();
            for m in 2..6 {
                work(&mut crew, &mut car, m, &mut w);
            }
            assert!(w.tyres[0].wet);
            for _ in 0..100 {
                tick(&mut w, [false, false, true, false]);
            }
            assert!(!w.tyres[0].service_wet);
            // Leaving clears a partial hold. A new stop receives the automatic choice.
            tick(&mut w, [false, false, false, true]);
            w.cars[0].state.set_vec(0x58, [0.; 3]);
            tick(&mut w, [false, false, false, true]);
            assert_eq!(w.tyres[0].hold, 0);
            w.cars[0].state.set_vec(0x58, w.pits[0].vec(0x16c));
            // Wait out the native cooldown before claiming the next stop.
            for _ in 0..100 {
                tick(&mut w, [false; 4]);
            }
            assert!(!w.tyres[0].service_wet);
        }
    }

    #[test]
    fn dry_pit_choice_appears_on_hold_and_stays_locked_while_its_change_is_pending() {
        let mut w = world(1);
        w.cars[0].state.set_vec(0x58, w.pits[0].vec(0x16c));
        w.cars[0].state.set(0xa0, 0.);
        let mut cars = w.cars.clone();
        update(&mut cars, &mut w, &[[false; 4]]).unwrap();
        let choice = |w: &World, cars: &[Vehicle]| {
            let mut observed = w.clone();
            observed.cars = cars.to_vec();
            crate::session::observation::Frame::from_world(&observed)
                .unwrap()
                .consumables[0]
                .tyre_choice
        };
        assert!(choice(&w, &cars).is_none());
        update(&mut cars, &mut w, &[[false, false, false, true]]).unwrap();
        assert_eq!(choice(&w, &cars).unwrap().hold, 1);
        for _ in 1..99 {
            update(&mut cars, &mut w, &[[false, false, false, true]]).unwrap();
        }
        assert_eq!(choice(&w, &cars).unwrap().hold, 99);
        // A completed choice stays shown, locked, while the key is held and after.
        let locked = Some(crate::physics::tyres::Choice {
            wet: true,
            hold: 100,
        });
        update(&mut cars, &mut w, &[[false, false, false, true]]).unwrap();
        assert_eq!(choice(&w, &cars), locked);
        assert!(w.tyres[0].service_wet);
        update(&mut cars, &mut w, &[[false; 4]]).unwrap();
        assert_eq!(choice(&w, &cars), locked);
        assert!(w.tyres[0].service_wet);
    }

    #[test]
    fn automatic_pit_choice_confirms_itself_then_stays_locked_and_reopens_on_hold() {
        let mut w = world(1);
        w.pits.truncate(1);
        w.wetness = 0.2;
        w.cars[0].state.set_vec(0x58, w.pits[0].vec(0x16c));
        w.cars[0].state.set(0xa0, 0.);
        w.cars[0].state.set_vec(0x64, [0.; 3]);
        let tick = |w: &mut World, input| {
            let mut cars = std::mem::take(&mut w.cars);
            update(&mut cars, w, &[input]).unwrap();
            w.cars = cars;
        };
        let choice = |w: &World| {
            crate::session::observation::Frame::from_world(w)
                .unwrap()
                .consumables[0]
                .tyre_choice
        };
        const NEUTRAL: [bool; 4] = [false; 4];
        const DRY: [bool; 4] = [false, false, true, false];
        const WET: [bool; 4] = [false, false, false, true];
        tick(&mut w, NEUTRAL);
        assert_eq!(owner(&w.pits[0]), Some(0));
        let automatic = w.tyres[0].service_wet;
        let toward = |n: i8| if automatic { n } else { -n };
        assert_eq!(
            choice(&w),
            Some(crate::physics::tyres::Choice {
                wet: automatic,
                hold: 0
            })
        );
        for _ in 0..49 {
            tick(&mut w, NEUTRAL);
        }
        assert_eq!(choice(&w).unwrap().hold, toward(49));
        // A tap shows its own progress and hands back to the confirmation.
        let away = if automatic { DRY } else { WET };
        for _ in 0..10 {
            tick(&mut w, away);
        }
        assert_eq!(choice(&w).unwrap().hold, -toward(10));
        let restored = persistence::restore(&w, persistence::capture(&w)).unwrap();
        crate::assert_same_fields!(w, restored);
        tick(&mut w, NEUTRAL);
        assert_eq!(choice(&w).unwrap().hold, toward(60));
        for _ in 0..39 {
            tick(&mut w, NEUTRAL);
        }
        assert_eq!(choice(&w).unwrap().hold, toward(99));
        tick(&mut w, NEUTRAL);
        let locked = |wet: bool| {
            Some(crate::physics::tyres::Choice {
                wet,
                hold: if wet { 100 } else { -100 },
            })
        };
        assert_eq!(
            choice(&w),
            locked(automatic),
            "the automatic choice is locked"
        );
        assert_eq!(w.tyres[0].service_wet, automatic);
        for _ in 0..200 {
            tick(&mut w, NEUTRAL);
        }
        assert_eq!(choice(&w), locked(automatic));
        // Holding shows its progress; the completed hold locks the new request.
        tick(&mut w, away);
        assert_eq!(choice(&w).unwrap().hold, -toward(1));
        for _ in 1..100 {
            tick(&mut w, away);
        }
        assert_eq!(choice(&w), locked(!automatic));
        assert_eq!(w.tyres[0].service_wet, !automatic);
        // A new stop offers its automatic choice again.
        w.cars[0].state.set_vec(0x58, [0.; 3]);
        tick(&mut w, NEUTRAL);
        assert_eq!((owner(&w.pits[0]), w.tyres[0].confirm), (None, 0));
        w.cars[0].state.set_vec(0x58, w.pits[0].vec(0x16c));
        // Wait out the native cooldown before claiming the next stop.
        for _ in 0..100 {
            tick(&mut w, NEUTRAL);
        }
        assert_eq!(owner(&w.pits[0]), Some(0));
        assert!(choice(&w).is_some_and(|c| c.hold.unsigned_abs() < 100));
    }
}

mod slipstream_tests {
    use crate::assets::{car, track::Track};
    use crate::physics::{
        ai_module, persistence,
        slipstream::Slipstream,
        step,
        world::{Participant, World},
    };
    fn world() -> World {
        race_world(&[90, 100])
    }

    fn race_world(skills: &[u8]) -> World {
        let (mut w, track) = constructed(skills);
        ai_module::select(&mut w, &track, ai_module::AiModule::Gr2).unwrap();
        w
    }

    fn constructed(skills: &[u8]) -> (World, Track) {
        let track =
            Track::decode(include_bytes!("../../../assets/tracks/RR/Aragon.track")).unwrap();
        let car = car::decode_pack(include_bytes!("../../../assets/cars/RR/ReverseRally.car"))
            .unwrap()
            .remove(1);
        let roster: Vec<_> = skills
            .iter()
            .copied()
            .enumerate()
            .map(|(i, skill)| Participant {
                id: crate::physics::world::IDS[i].into(),
                car: car.clone(),
                skill: Some(skill),
            })
            .collect();
        let mut w =
            World::construct(&track, &roster, 0, Default::default(), 0, None, false).unwrap();
        w.slipstream = Slipstream::High;
        w.contact_car = skills.len() - 1;
        (w, track)
    }

    #[test]
    fn slipstream_world_restore_and_recorded_decisions_preserve_every_field() {
        let mut w = world();
        for _ in 0..150 {
            step::advance(&mut w, &[[false; 4]; 2]).unwrap();
        }
        let mut restored = persistence::restore_binary(&w, w.fields()).unwrap();
        let schema = crate::recording::Schema::new(&w);
        let image = schema.capture(&w, &serde_json::Value::Null).unwrap();
        let (decoded, _) = schema.restore_world(&w, &image, false).unwrap();
        crate::assert_same_fields!(decoded, w);
        let mut wrong = w.clone();
        wrong.slipstream = Slipstream::Off;
        let mut forecast = w.road_forecast_snapshot();
        assert!(w.same_forecast_inputs(&forecast));
        forecast.slipstream = Slipstream::Off;
        assert!(!w.same_forecast_inputs(&forecast));
        assert!(persistence::restore_binary(&wrong, w.fields()).is_err());
        assert!(schema.capture(&wrong, &serde_json::Value::Null).is_err());
        for _ in 0..50 {
            let mut recorded = w.clone();
            let events = step::advance_observed(&mut w, &[[false; 4]; 2], None).unwrap();
            step::advance(&mut restored, &[[false; 4]; 2]).unwrap();
            step::advance_observed(&mut recorded, &[[false; 4]; 2], Some(&events.decisions))
                .unwrap();
            crate::assert_same_fields!(restored, w);
            crate::assert_same_fields!(recorded, w);
        }
    }
}

mod tyres_tests {
    fn stops(w: &World, slot: usize) -> bool {
        weather_stop(&w.cars[slot], slot, w)
    }

    use crate::assets::{car, track::Track};
    use crate::physics::{
        persistence, step,
        tyres::*,
        world::{Participant, Settings, World},
    };
    pub(crate) fn world(count: usize) -> World {
        let track = Track::decode(include_bytes!("../../../assets/tracks/RR/kaward.trk")).unwrap();
        let car = car::decode_pack(include_bytes!("../../../assets/cars/RR/ReverseRally.car"))
            .unwrap()
            .remove(0);
        let roster = (0..count)
            .map(|i| Participant {
                id: crate::physics::world::IDS[i].into(),
                car: car.clone(),
                skill: None,
            })
            .collect::<Vec<_>>();
        let mut w = World::construct(
            &track,
            &roster,
            17,
            Settings::default(),
            0,
            Some(10),
            count > 6,
        )
        .unwrap();
        w.leader_lap = 0;
        w
    }

    fn fixed(w: &mut World, rain: crate::weather::Rain, water: f32) {
        w.weather.mode = crate::weather::Mode::Fixed;
        w.weather.rain = rain;
        w.wetness = water;
    }

    #[test]
    fn strategy_state_survives_checkpoints_recordings_and_forecast_snapshots() {
        let mut w = world(2);
        fixed(&mut w, crate::weather::Rain::Light, 0.4);
        let template = w.clone();
        w.tyre_strategy[0] = Strategy {
            line_deficit: 0.21,
            wear_rate: 0.00003,
            lap: 3,
            lap_start: 12345,
            lap_ticks: 3100,
            checked: 2,
            aggression: 5,
        };
        w.tyre_strategy[1].line_deficit = -0.;
        let restored = persistence::restore(&template, persistence::capture(&w)).unwrap();
        let schema = crate::recording::Schema::new(&template);
        let image = schema.capture(&w, &serde_json::Value::Null).unwrap();
        let (recorded, _) = schema.restore_world(&template, &image, false).unwrap();
        for other in [&restored, &recorded, &w.clone()] {
            crate::assert_same_fields!(*other, w);
            for slot in 0..2 {
                assert_eq!(stops(other, slot), stops(&w, slot));
                assert_eq!(
                    service_wet(&other.cars[slot], slot, other),
                    service_wet(&w.cars[slot], slot, &w)
                );
            }
        }
        let mut forecast = w.road_forecast_snapshot();
        assert!(w.same_forecast_inputs(&forecast));
        forecast.tyre_strategy[1].line_deficit = 0.;
        assert!(!w.same_forecast_inputs(&forecast), "Signed zeros are state");
        for (offset, value) in [
            (0, f32::NAN.to_le_bytes().to_vec()),
            (0, 0.31_f32.to_le_bytes().to_vec()),
            (4, (-1_f32).to_le_bytes().to_vec()),
            (18, 0_u32.to_le_bytes().to_vec()),
        ] {
            let mut bytes = strategy_bytes(&w.tyre_strategy);
            bytes[offset..offset + value.len()].copy_from_slice(&value);
            assert!(restore_strategy(&mut w.tyre_strategy.clone(), &bytes).is_err());
        }
        let bytes = strategy_bytes(&w.tyre_strategy);
        assert!(restore_strategy(&mut w.tyre_strategy.clone(), &bytes[1..]).is_err());
    }

    #[test]
    fn compound_and_pending_service_restore_complete_worlds() {
        let mut w = world(2);
        let template = w.clone();
        w.tyres[0] = State {
            wet: true,
            service_wet: false,
            hold: -57,
            confirm: 100,
        };
        w.tyres[1] = State {
            wet: false,
            service_wet: true,
            hold: 81,
            confirm: 43,
        };
        let mut restored = persistence::restore(&template, persistence::capture(&w)).unwrap();
        let schema = crate::recording::Schema::new(&template);
        let image = schema.capture(&w, &serde_json::Value::Null).unwrap();
        let (mut recorded, _) = schema.restore_world(&template, &image, false).unwrap();
        crate::assert_same_fields!(w, restored);
        crate::assert_same_fields!(w, recorded);
        for _ in 0..100 {
            let input = [[true, false, false, false]; 2];
            step::advance(&mut w, &input).unwrap();
            step::advance(&mut restored, &input).unwrap();
            step::advance(&mut recorded, &input).unwrap();
        }
        crate::assert_same_fields!(w, restored);
        crate::assert_same_fields!(w, recorded);
        // An invalid compound, a confirmation past its second, a short field.
        for hex in ["0200000000000000", "0000006500000000", "02000000"] {
            let mut bad = persistence::capture(&w);
            let field = bad.iter_mut().find(|f| f.path == "/world/tyres").unwrap();
            field.hex = hex.into();
            assert!(persistence::restore(&template, bad).is_err());
        }
    }
}

mod spatial_tests {
    use crate::physics::world::World;
    use std::{collections::BTreeMap, path::Path};
    fn same(a: &World, b: &World) {
        let differing = a.differing_fields(b);
        assert!(differing.is_empty(), "World fields differ: {differing:?}");
    }

    #[test]
    fn checkpoint_replay_fork_reset_and_failed_batch_preserve_index_validity() {
        use crate::{recording::Schema, session::Session};
        use serde_json::{Value, json};
        let root = Path::new(env!("GAME_ROOT"));
        let mut options = json!({"track":root.join("assets/tracks/RR/kaward.trk"),"car":root.join("assets/cars/RR/ReverseRally.car"),"car_name":"Marshal","palette":root.join("assets/palettes/RR/ReverseRally.pal"),"no_scenery":true,"benchmark_cars":24,"benchmark_skill":100});
        let settings = crate::settings::GameSettings::default();
        options["benchmark_consumables"] = json!(settings.consumables);
        options["benchmark_recovery"] = json!(settings.game.recovery);
        options["benchmark_lighting"] = json!(settings.game.lighting);
        let dir = std::env::temp_dir().join(format!("rr-spatial-{}", crate::profiles::new_id()));
        std::fs::create_dir(&dir).unwrap();
        let mut indexed = Session::new(&options, &dir).unwrap();
        let mut exhaustive = indexed.clone();
        exhaustive.world.objects.exhaustive = true;
        let mut ids = BTreeMap::new();
        let mut request = |s: &mut Session, op: &str, body: Value| -> anyhow::Result<()> {
            use crate::session::transport::{Applied, Request, StepRequest};
            let id = ids.entry(s as *mut Session as usize).or_insert(0_u64);
            *id += 1;
            let header = Request {
                id: *id,
                tick: s.tick,
                generation: s.generation,
            };
            if op == "reset" {
                s.reset(header)?;
                return Ok(());
            }
            let (controls, recorded) = if body.is_object() {
                (body["controls"].clone(), body.get("recorded").cloned())
            } else {
                (body, None)
            };
            let ids = s.world.ids.clone();
            let controls = controls
                .as_array()
                .unwrap()
                .iter()
                .map(|frame| crate::session::input_frame(frame, &ids))
                .collect::<anyhow::Result<Vec<_>>>()?;
            let recorded = recorded
                .map(|recorded| {
                    recorded
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|d| Applied::recorded_decisions(&json!({ "decisions": d }), &ids))
                        .collect::<anyhow::Result<Vec<_>>>()
                })
                .transpose()?;
            s.step_diagnostic(
                StepRequest {
                    id: header.id,
                    tick: header.tick,
                    generation: header.generation,
                    controls: &controls,
                    race_context: None,
                    recover: &[],
                },
                recorded.as_deref(),
            )?;
            Ok(())
        };
        let inputs = serde_json::to_value(
            indexed
                .world
                .ids
                .iter()
                .map(|s| (s.clone(), [0_u8; 4]))
                .collect::<BTreeMap<_, _>>(),
        )
        .unwrap();
        request(&mut indexed, "step", json!(vec![inputs.clone(); 3])).unwrap();
        request(&mut exhaustive, "step", json!(vec![inputs.clone(); 3])).unwrap();
        same(&indexed.world, &exhaustive.world);
        let schema = Schema::new(&indexed.world);
        let image = schema.capture(&indexed.world, &Value::Null).unwrap();
        let mut resumed =
            Session::from_checkpoint(indexed.checkpoint().unwrap(), &json!({"no_scenery":true}))
                .unwrap();
        let mut fork = indexed.fork_recorded(&schema, &image).unwrap();
        for s in [&mut indexed, &mut exhaustive, &mut resumed, &mut fork] {
            request(s, "step", json!(vec![inputs.clone(); 4])).unwrap();
        }
        same(&indexed.world, &exhaustive.world);
        same(&indexed.world, &resumed.world);
        same(&indexed.world, &fork.world);
        let before = indexed.world.fields();
        let before_tick = indexed.tick;
        // Reject the second recorded AI decision after a valid first tick. The
        // scratch world's movement and derived cache must not escape the batch.
        let mut oracle = indexed.clone();
        let event = oracle
            .step_diagnostic(
                crate::session::transport::StepRequest {
                    id: 3,
                    tick: oracle.tick,
                    generation: oracle.generation,
                    controls: &[crate::session::input_frame(&inputs, &oracle.world.ids).unwrap()],
                    race_context: None,
                    recover: &[],
                },
                None,
            )
            .unwrap();
        let first = event.events[0].diagnostic()["decisions"].clone();
        let mut bad = first.clone();
        bad[&indexed.world.ids[0]]["before"] = json!("invalid");
        assert!(
            request(
                &mut indexed,
                "step",
                json!({"controls":[inputs.clone(),inputs.clone()],"recorded":[first,bad]})
            )
            .is_err()
        );
        assert_eq!(indexed.world.fields(), before);
        assert_eq!(indexed.tick, before_tick);
        request(&mut indexed, "step", json!([inputs.clone()])).unwrap();
        same(&indexed.world, &oracle.world);
        request(&mut indexed, "reset", Value::Null).unwrap();
        request(&mut exhaustive, "reset", Value::Null).unwrap();
        exhaustive.world.objects.exhaustive = true;
        request(&mut indexed, "step", json!(vec![inputs.clone(); 3])).unwrap();
        request(&mut exhaustive, "step", json!(vec![inputs; 3])).unwrap();
        same(&indexed.world, &exhaustive.world);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
