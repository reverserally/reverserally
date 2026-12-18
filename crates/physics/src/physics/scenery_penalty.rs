//! Fixed-tick scenery penalties shared by Hotlap and qualifying.
use super::{math::V3, records::Vehicle, world::World};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SceneryPenalty {
    #[default]
    Off,
    HumanOnly,
    On,
}

impl SceneryPenalty {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::HumanOnly => "Human only",
            Self::On => "On",
        }
    }
}

/// The longest penalty, reached by hits that would take half the car's
/// condition or more.
pub const TICKS: u8 = 250;
pub const SPEED_LIMIT: f32 = 15.;
/// The penalty counts down only while the car runs this close to the limit.
const SERVING_SPEED: f32 = SPEED_LIMIT * 0.9;
/// The impact strength above which full damage starts to wear the car.
const DAMAGING_STRENGTH: f32 = 50.;
/// The strength one impact needs to add half of the 65,536 condition points
/// at 100% damage, and so the longest penalty.
const FULL_PENALTY_STRENGTH: f32 = 65_536. / 100. / 2.;

pub(crate) fn hit(world: &mut World, strength: f32, normal: V3) {
    // Judge the hit by the damage it would do at 100% scenery damage, whatever
    // the session's damage setting: soft obstacles and brushes that would not
    // mark the car cost nothing. Each damaging impact adds its share of the
    // longest penalty, so one hard hit and several smaller ones count alike.
    // Support faces carry the car rather than stop it.
    let slot = world.contact_car;
    if world.hotlap
        && normal[1].abs() <= 0.5
        && strength > DAMAGING_STRENGTH
        && match world.scenery_penalty {
            SceneryPenalty::Off => false,
            SceneryPenalty::HumanOnly => world.skills[slot].is_none(),
            SceneryPenalty::On => true,
        }
    {
        let added = (strength * f32::from(TICKS) / FULL_PENALTY_STRENGTH).ceil();
        let ticks = &mut world.scenery_penalty_ticks[slot];
        *ticks = (f32::from(*ticks) + added).min(f32::from(TICKS)) as u8;
    }
}

/// Cap the car and serve one tick of its penalty if the cap is holding it.
/// A hit usually leaves the car far slower than the limit, and recovering
/// from it must not use up the penalty before the cap ever bites.
pub(crate) fn serve(car: &mut Vehicle, ticks: &mut u8) {
    cap(car, *ticks);
    let [x, _, z] = car.state.vec(0x64);
    if *ticks > 0 && f64::from(x).hypot(f64::from(z)) >= f64::from(SERVING_SPEED) {
        *ticks -= 1;
    }
}

pub(crate) fn cap(car: &mut Vehicle, ticks: u8) {
    if ticks == 0 {
        return;
    }
    let [x, y, z] = car.state.vec(0x64);
    let speed = f64::from(x).hypot(f64::from(z));
    if speed > f64::from(SPEED_LIMIT) {
        // Leave vertical motion intact and round below the horizontal limit.
        let scale = (f64::from(SPEED_LIMIT) - 0.000002) / speed;
        car.state.set_vec(
            0x64,
            [
                (f64::from(x) * scale) as f32,
                y,
                (f64::from(z) * scale) as f32,
            ],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::{collision, records::CarRecord, records::Definition, tyres, vehicle};

    #[test]
    fn scenery_penalty_scales_with_full_damage_and_only_the_impacted_hotlap_car() {
        let mut w = tyres::tests::world(2);
        w.contact_car = 1;
        hit(&mut w, 1000., [1., 0., 0.]);
        assert_eq!(w.scenery_penalty_ticks, [0, 0]);
        w.hotlap = true;
        w.observe_scenery = false;
        for (strength, normal) in [
            (1000., [0., 1., 0.]),
            (1000., [0.6, 0.8, 0.]),
            (50., [1., 0., 0.]),
            (0., [0., 0., 1.]),
        ] {
            hit(&mut w, strength, normal);
            assert_eq!(w.scenery_penalty_ticks, [0, 0]);
        }
        // The session's damage setting does not soften the penalty.
        for damage in [0, 100] {
            w.settings.damage = damage;
            w.scenery_penalty_ticks.fill(0);
            hit(&mut w, 50.1, [1., 0., 0.]);
            assert_eq!(w.scenery_penalty_ticks, [0, 39]);
            w.scenery_penalty_ticks.fill(0);
            // 100 would take 10,000 of 65,536 condition points: 0.77 s, as
            // half the condition would cost the full 2.5 s.
            hit(&mut w, 100., [0., 0., -1.]);
            assert_eq!(w.scenery_penalty_ticks, [0, 77]);
            hit(&mut w, 100., [0.8, 0., 0.6]);
            assert_eq!(w.scenery_penalty_ticks, [0, 154]);
            hit(&mut w, 100., [0.6, 0., 0.8]);
            assert_eq!(w.scenery_penalty_ticks, [0, 231]);
            hit(&mut w, 100., [-1., 0., 0.]);
            assert_eq!(w.scenery_penalty_ticks, [0, TICKS]);
            hit(&mut w, 1e9, [-1., 0., 0.]);
            assert_eq!(w.scenery_penalty_ticks, [0, TICKS]);
        }
        // Terrain and car damage events do not enter the scenery path.
        w.scenery_penalty_ticks.fill(0);
        let mut car = w.cars[1].clone();
        vehicle::impact(&mut car, &mut w, 1000., [0.; 3], false);
        vehicle::car_impact(&mut car, &mut w, 1000., [0.; 3], false);
        assert_eq!(w.scenery_penalty_ticks, [0, 0]);
    }

    #[test]
    fn scenery_penalty_counts_down_only_while_the_cap_holds_the_car() {
        let mut car = Vehicle {
            state: CarRecord::default(),
            definition: Definition::default(),
        };
        for (velocity, served) in [
            ([0., 0., 0.], false),
            ([8., -9., 6.], false),
            ([0., 30., 13.4], false),
            ([0., 0., 13.5], true),
            ([12., 0., -9.], true),
            ([-30., 0., 40.], true),
        ] {
            car.state.set_vec(0x64, velocity);
            let mut ticks = 100;
            serve(&mut car, &mut ticks);
            assert_eq!(ticks, if served { 99 } else { 100 }, "{velocity:?}");
            let [x, _, z] = car.state.vec(0x64);
            assert!(f64::from(x).hypot(f64::from(z)) <= 15.);
        }
        let mut ticks = 0;
        serve(&mut car, &mut ticks);
        assert_eq!(ticks, 0);
    }

    #[test]
    fn scenery_penalty_caps_forward_reverse_and_sliding_without_changing_vertical_motion() {
        let mut car = Vehicle {
            state: CarRecord::default(),
            definition: Definition::default(),
        };
        for velocity in [[30., -9., 40.], [-30., 9., -40.], [0., 7., 50.]] {
            car.state.set_vec(0x64, velocity);
            cap(&mut car, 0);
            assert_eq!(car.state.vec(0x64), velocity);
            cap(&mut car, 1);
            let [x, y, z] = car.state.vec(0x64);
            assert!(f64::from(x).hypot(f64::from(z)) <= 15.);
            assert_eq!(y, velocity[1]);
            assert!((x * velocity[2] - z * velocity[0]).abs() < 0.0001);
        }
        for velocity in [[0., -0., 0.], [3., -100., 4.], [15., 1., 0.]] {
            car.state.set_vec(0x64, velocity);
            let before = car.state.raw;
            cap(&mut car, 200);
            assert_eq!(car.state.raw, before);
        }
    }

    /// The penalty that damage dealt at 100% earns, before rounding.
    fn share(damage: u16) -> f32 {
        f32::from(damage) * f32::from(TICKS) / (FULL_PENALTY_STRENGTH * 100.)
    }

    /// Check one contact against the damage it dealt at 100% to an undamaged
    /// car. A single impact rounds its share of the longest penalty up.
    fn assert_penalty_follows_damage(w: &World, car: &Vehicle, context: &str) {
        let share = share(car.state.u16(0xe2));
        let ticks = f32::from(w.scenery_penalty_ticks[w.contact_car]);
        assert!(
            ticks >= share.min(f32::from(TICKS)) && ticks <= (share + 1.).min(f32::from(TICKS)),
            "{context}: {ticks} ticks for damage share {share}"
        );
    }

    fn wall() -> collision::Response {
        collision::Response {
            thickness: 1.,
            friction: 1.,
            bounce: 1.5,
            correction: 1.,
        }
    }

    #[test]
    fn scenery_penalty_follows_plane_and_radial_hit_damage_but_ignores_vertical_support() {
        let mut w = tyres::tests::world(1);
        w.hotlap = true;
        w.settings.damage = 100;
        let template = w.cars[0].clone();
        for radial in [false, true] {
            for vertical in [false, true] {
                for speed in [8., 20.] {
                    let mut car = template.clone();
                    car.state.set_vec(0x7c, [1., 0., 0.]);
                    car.state.set_vec(0x88, [0., 1., 0.]);
                    car.state.set_vec(0x94, [0., 0., 1.]);
                    car.state.set_vec(
                        0x58,
                        if vertical {
                            [0., 0.5, 0.]
                        } else {
                            [0.5, 0., 0.]
                        },
                    );
                    car.state.set_vec(
                        0x64,
                        if vertical {
                            [0., -speed, 0.]
                        } else {
                            [-speed, 0., 0.]
                        },
                    );
                    car.state.set_vec(0x70, [0.; 3]);
                    car.state.set_u16(0xe2, 0);
                    w.scenery_penalty_ticks.fill(0);
                    let hit = if radial {
                        collision::radial(&mut car, &mut w, [0.; 3], None, wall())
                    } else {
                        collision::plane(
                            &mut car,
                            &mut w,
                            [0.; 3],
                            if vertical { [0., 1., 0.] } else { [1., 0., 0.] },
                            wall(),
                        )
                    };
                    assert!(hit.active);
                    assert!(car.state.u16(0xe2) > 0, "no damage at {speed}");
                    if vertical {
                        assert_eq!(w.scenery_penalty_ticks, [0]);
                    } else {
                        let context = format!("radial {radial}, speed {speed}");
                        assert_penalty_follows_damage(&w, &car, &context);
                        assert!(w.scenery_penalty_ticks[0] > 0, "{context}");
                    }
                }
            }
        }
    }

    #[test]
    fn scenery_penalty_charges_scrapes_and_corner_brushes_only_their_damage() {
        let mut w = tyres::tests::world(1);
        w.hotlap = true;
        w.settings.damage = 100;
        let diagonal = std::f32::consts::FRAC_1_SQRT_2;
        let template = w.cars[0].clone();
        // A shallow scrape at native grip, the same scrape with a large
        // friction response, and a rotating corner while moving along the wall.
        for (case, forward, velocity, spin, grip) in [
            ("scrape", [0., 0., 1.], [-1., 0., 40.], 0., None),
            (
                "grippy scrape",
                [0., 0., 1.],
                [-1., 0., 20.],
                0.,
                Some(100.),
            ),
            ("corner", [diagonal, 0., diagonal], [0., 0., 40.], -6., None),
        ] {
            let mut car = template.clone();
            car.state.set_vec(0x7c, [forward[2], 0., -forward[0]]);
            car.state.set_vec(0x88, [0., 1., 0.]);
            car.state.set_vec(0x94, forward);
            car.state.set_vec(0x58, [0.5, 0., 0.]);
            car.state.set_vec(0x64, velocity);
            car.state.set_vec(0x70, [0., spin, 0.]);
            car.state.set_u16(0xe2, 0);
            if let Some(grip) = grip {
                car.state.set(0xd0, grip);
            }
            w.scenery_penalty_ticks.fill(0);
            assert!(collision::plane(&mut car, &mut w, [0.; 3], [1., 0., 0.], wall()).active);
            assert_penalty_follows_damage(&w, &car, case);
            // Far below the longest penalty a head-on hit can earn.
            assert!(w.scenery_penalty_ticks[0] < TICKS / 4, "{case}");
        }
    }

    #[test]
    fn scenery_penalty_spares_hay_bale_hits_that_would_not_damage_the_car() {
        use crate::{
            assets::{car, track::Track},
            physics::{
                objects,
                world::{Participant, Settings},
            },
        };
        let cars = car::decode_pack(include_bytes!(
            "../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap();
        for bytes in [
            include_bytes!("../../../../assets/tracks/RR/DerryringOvl.trk").as_slice(),
            include_bytes!("../../../../assets/tracks/RR/Sokol.track").as_slice(),
        ] {
            let track = Track::decode(bytes).unwrap();
            for car in &cars[..2] {
                let roster = [Participant {
                    id: "Player".into(),
                    car: car.clone(),
                    skill: None,
                }];
                let settings = Settings {
                    damage: 100,
                    ..Settings::default()
                };
                let mut w =
                    World::construct_hotlap(&track, &roster, 0, settings, None, false, &[0])
                        .unwrap();
                let bale = w
                    .objects
                    .iter()
                    .skip(6)
                    .find(|o| {
                        o.raw[0] == 3
                            || crate::gr2_objects::get(o.raw[0])
                                .is_some_and(|s| matches!(s.source, 16 | 21 | 22))
                    })
                    .expect("fixture hay bale")
                    .clone();
                let mut isolated = w.objects.iter().take(6).cloned().collect::<Vec<_>>();
                isolated.push(bale.clone());
                w.objects = isolated.into();
                let template = w.cars[0].clone();
                for speed in [15., template.param(0xa8)] {
                    for [dx, dz] in [[1., 0.], [-1., 0.], [0., 1.], [0., -1.]] {
                        let context = format!(
                            "GR2 {}, kind {}, speed {speed}, direction {dx} {dz}",
                            track.gr2.is_some(),
                            bale.raw[0]
                        );
                        let mut v = template.clone();
                        v.state.set_vec(0x7c, [dz, 0., -dx]);
                        v.state.set_vec(0x88, [0., 1., 0.]);
                        v.state.set_vec(0x94, [dx, 0., dz]);
                        let p = bale.vec(4);
                        v.state
                            .set_vec(0x58, [p[0] - dx * 8., p[1] + v.param(0x14), p[2] - dz * 8.]);
                        v.state.set_vec(0x64, [dx * speed, 0., dz * speed]);
                        v.state.set_vec(0x70, [0.; 3]);
                        v.state.set_u16(0xe2, 0);
                        w.scenery_penalty_ticks.fill(0);
                        // Follow the whole hit without integration so the
                        // penalty accumulates beside the damage it mirrors.
                        let mut saw_contact = false;
                        for _ in 0..200 {
                            let before = v.state.vec(0x64);
                            objects::car_dispatch(&mut v, &mut w);
                            saw_contact |= v.state.vec(0x64) != before;
                            let [x, y, z] = v.state.vec(0x58);
                            let [vx, vy, vz] = v.state.vec(0x64);
                            v.state
                                .set_vec(0x58, [x + vx * 0.01, y + vy * 0.01, z + vz * 0.01]);
                        }
                        assert!(saw_contact, "{context}: no contact");
                        let damage = v.state.u16(0xe2);
                        let ticks = w.scenery_penalty_ticks[0];
                        assert_eq!(ticks > 0, damage > 0, "{context}: {ticks} ticks, {damage}");
                        let share = share(damage);
                        assert!(f32::from(ticks) >= share.min(f32::from(TICKS)), "{context}");
                        if speed == 15. {
                            assert_eq!(ticks, 0, "{context}");
                        }
                    }
                }
            }
        }
    }
}
