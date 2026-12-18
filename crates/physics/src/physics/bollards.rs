//! Root-hinged GR2 markers. Bend and spring velocity belong to the fixed-step world.
use super::{
    math::*,
    records::{ObjectRecord, Vehicle},
    world::World,
};

pub const KIND: u8 = 178;

// The static placement/heading remain at 4/16. Unused cone dynamics store the
// two horizontal bend angles (32/36) and their angular velocities (40/44).
fn overlaps(v: &Vehicle, o: &ObjectRecord) -> bool {
    let d = sub(o.vec(4), v.state.vec(0x58));
    let dims = v.definition.vec(0x10);
    if d[0].hypot(d[2]) > dims.into_iter().sum::<f32>() + 0.32 {
        return false;
    }
    let half_height = (0..3).map(|i| v.basis(i)[1].abs() * dims[i]).sum::<f32>();
    let bottom = v.state.vec(0x58)[1] - half_height;
    if bottom > o.vec(4)[1] + 1.9 || v.state.vec(0x58)[1] + half_height < o.vec(4)[1] {
        return false;
    }
    // Oriented footprint, expanded by the marker's narrow stem.
    let horizontal = [d[0], 0., d[2]];
    xyz(horizontal, v.basis(0)).abs() < dims[0] + 0.32
        && xyz(horizontal, v.basis(2)).abs() < dims[2] + 0.32
}

pub fn contact(v: &mut Vehicle, o: &ObjectRecord) -> u8 {
    if !overlaps(v, o) {
        return 0;
    }
    let wheels = wheel_contact(v, o);
    // Resistance disappears as the hinge folds. Supporting the car continuously
    // above the road would unload its tyres and prevent acceleration in a field.
    let resistance = (1. - o.get(32).hypot(o.get(36)) / 0.35).clamp(0., 1.);
    if resistance == 0. {
        return wheels;
    }
    let bottom = v.state.vec(0x58)[1] - v.param(0x14);
    let depth = o.vec(4)[1] + 0.03 * resistance - bottom;
    if depth > 0. && bottom > o.vec(4)[1] - 0.3 {
        let mut velocity = v.state.vec(0x64);
        // A soft three-centimetre foot. Repeated/dense contacts cannot stack
        // impulses, brake the car, or launch it like a rigid sunk tyre.
        velocity[1] = velocity[1].max((depth * 8.).min(0.1 * resistance));
        v.state.set_vec(0x64, velocity);
    }
    wheels
}

pub(super) fn wheel_lever(v: &Vehicle, wheel: usize) -> V3 {
    let mut local = v.wheel(wheel);
    // Visual wheel Y/radius need not match the native ground-contact plane.
    local[1] = -v.param(0x14);
    add(
        add(scale(v.basis(0), local[0]), scale(v.basis(1), local[1])),
        scale(v.basis(2), local[2]),
    )
}

/// Native body support distributes load even to raised corners. Unload only
/// wheels kicked by a bollard, restoring their normal load as they settle.
/// Run after all scenery contacts so bridge/deck support heights are included.
pub fn support(v: &mut Vehicle, wheels: &mut u8) {
    if *wheels == 0 {
        return;
    }
    let total = (0..4).map(|i| v.state.get(0xa4 + i * 4)).sum::<f32>();
    for wheel in 0..4 {
        if *wheels & (1 << wheel) == 0 {
            continue;
        }
        let lever = wheel_lever(v, wheel);
        let clearance = v.state.vec(0x58)[1] + lever[1] - v.point(wheel)[1];
        let rising = add(v.state.vec(0x64), cross(lever, v.state.vec(0x70)))[1];
        if clearance <= 0.015 && rising <= 0.05 {
            *wheels &= !(1 << wheel);
            continue;
        }
        let support = (1. - clearance.max(0.) / 0.06).clamp(0., 1.);
        let support = if rising > 0.2 {
            support.min(0.25)
        } else {
            support
        };
        v.state
            .set(0xa4 + wheel * 4, v.state.get(0xa4 + wheel * 4) * support);
    }
    // The grounded wheels carry the body's existing normal force. Preserve
    // that total when some support remains, but redistribute steering authority
    // away from the lifted corner. Otherwise dense rows artificially remove
    // engine traction even though most of the car remains on the road.
    let remaining = (0..4).map(|i| v.state.get(0xa4 + i * 4)).sum::<f32>();
    if remaining > 0.000001 && remaining < total {
        for wheel in 0..4 {
            let load = v.state.get(0xa4 + wheel * 4);
            v.state.set(0xa4 + wheel * 4, load * (total / remaining));
        }
    }
}

fn wheel_contact(v: &mut Vehicle, o: &ObjectRecord) -> u8 {
    let mut wheels = 0;
    for wheel in 0..4 {
        let lever = wheel_lever(v, wheel);
        let center = add(v.state.vec(0x58), lever);
        let radius = v.param(0x1c + 4 * wheel);
        if radius <= 0. {
            continue;
        }
        let bottom = center[1];
        if bottom > o.vec(4)[1] + 0.12 || bottom < o.vec(4)[1] - 0.4 {
            continue;
        }
        let velocity = add(v.state.vec(0x64), cross(lever, v.state.vec(0x70)));
        let delta = [velocity[0] * 0.01, velocity[2] * 0.01];
        let distance = [center[0] - o.vec(4)[0], center[2] - o.vec(4)[2]];
        let before = [distance[0] - delta[0], distance[1] - delta[1]];
        let contact_radius = 0.32 + radius * 0.35;
        let travel_squared = delta[0] * delta[0] + delta[1] * delta[1];
        if travel_squared < 0.000001 || before[0].hypot(before[1]) <= contact_radius {
            continue;
        }
        let t = (-(before[0] * delta[0] + before[1] * delta[1]) / travel_squared).clamp(0., 1.);
        if (before[0] + t * delta[0]).hypot(before[1] + t * delta[1]) > contact_radius {
            continue;
        }

        // A brief kick at the wheel entering the foot, including after the
        // bumper folds the stem. Do not support the whole car above the road
        // while it remains over the marker. Match the native contact inertia
        // and angular-velocity convention so the struck corner rises.
        let target = (velocity[0].hypot(velocity[2]) * 0.12).min(1.1);
        let lift = (target - velocity[1]).max(0.);
        if lift <= 0.001 {
            continue;
        }
        wheels |= 1 << wheel;
        kick(v, lever, lift, 0.1);
    }
    wheels
}

pub(super) fn kick(v: &mut Vehicle, lever: V3, lift: f32, cap: f32) {
    let inertia = v.state.get(0xc4);
    let impulse = lift / (1. + (lever[0] * lever[0] + lever[2] * lever[2]) * inertia);
    let force = [0., impulse, 0.];
    // Retain support from the rest of the car: most of this response is
    // roll/pitch, with a separately capped whole-body lift.
    let mut linear = v.state.vec(0x64);
    linear[1] += impulse.min((cap - linear[1]).max(0.));
    v.state.set_vec(0x64, linear);
    v.state.set_vec(
        0x70,
        add(v.state.vec(0x70), scale(cross(force, lever), inertia)),
    );
}

pub fn update(w: &mut World) {
    for id in w.objects.bollards() {
        let o = &w.objects[id];
        let mut target = [0.; 2];
        let mut pressed = false;
        for v in &w.cars {
            if !overlaps(v, o) {
                continue;
            }
            pressed = true;
            // Keep the bend direction while covered, even if the car stops or
            // another car overlaps. A fresh hit follows the incoming car.
            let mut direction = [o.get(32), o.get(36)];
            if direction[0].hypot(direction[1]) < 0.05 {
                let velocity = v.state.vec(0x64);
                direction = [velocity[0], velocity[2]];
                if direction[0].hypot(direction[1]) < 0.1 {
                    let d = sub(o.vec(4), v.state.vec(0x58));
                    direction = [d[0], d[2]];
                }
                if direction[0].hypot(direction[1]) < 0.001 {
                    direction = [v.basis(2)[0], v.basis(2)[2]];
                }
            }
            let length = direction[0].hypot(direction[1]).max(0.001);
            target = direction.map(|x| x / length * 1.48);
            break;
        }
        let o = &mut w.objects.contact_records()[id];
        let (stiffness, damping) = if pressed { (1600., 80.) } else { (100., 15.) };
        for (i, target) in target.into_iter().enumerate() {
            let angle = o.get(32 + i * 4);
            let velocity = o.get(40 + i * 4);
            let velocity = velocity + ((target - angle) * stiffness - velocity * damping) * 0.01;
            let angle = angle + velocity * 0.01;
            if !pressed && angle.abs() < 0.00001 && velocity.abs() < 0.0001 {
                o.set(32 + i * 4, 0.);
                o.set(40 + i * 4, 0.);
            } else {
                o.set(32 + i * 4, angle);
                o.set(40 + i * 4, velocity);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        assets::{car, track::Track},
        physics::{step, world::Participant},
    };

    fn world(count: usize) -> World {
        let mut track =
            Track::decode(include_bytes!("../../../../assets/tracks/RR/kaward.trk")).unwrap();
        // Leave room for the run past the obstacles at (100, 100).
        track.size = 200;
        track.water = 0;
        track.heights.fill(0);
        track.land.fill(1);
        let car = car::decode_pack(include_bytes!(
            "../../../../assets/cars/RR/ReverseRally.car"
        ))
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
    fn gr2_cone_tumbles_farther_than_gr1_and_kicks_a_little_more_than_a_bollard() {
        use crate::physics::gr2_cones;
        let mut template = world(1);
        let x = 100. + template.cars[0].wheel(0)[0];
        template.objects[6].set_vec(4, [x, 0., 106.]);
        let drive = |kind| {
            let mut clear = template.clone();
            clear.objects[6].raw[0] = 0;
            let mut w = template.clone();
            let o = &mut w.objects[6];
            o.raw[0] = kind;
            if kind == 36 {
                o.raw[28] = 1;
                o.set(32, 0.001);
                o.set(48, 0.8);
            } else if kind == gr2_cones::KIND {
                gr2_cones::init(o);
            }
            let mut peak = 0f32;
            let mut airborne = 0f32;
            let mut inverted = false;
            for _ in 0..80 {
                step::advance(&mut w, &[[true, false, false, false]]).unwrap();
                step::advance(&mut clear, &[[true, false, false, false]]).unwrap();
                // Normal loaded tyres sit below the unloaded contact plane.
                let height = |car: &Vehicle| car.state.vec(0x58)[1] + wheel_lever(car, 0)[1];
                peak = peak.max(height(&w.cars[0]) - height(&clear.cars[0]));
                airborne = airborne.max(w.objects[6].get(8));
                inverted |= w.objects[6].get(20).abs() > 2.9;
            }
            let speed = w.cars[0].state.vec(0x64)[2];
            for _ in 0..350 {
                crate::physics::objects::move_objects(&mut w);
                gr2_cones::update(&mut w);
            }
            let o = &w.objects[6];
            let distance = (o.get(4) - x).hypot(o.get(12) - 106.);
            println!(
                "kind {kind}: peak {peak}, speed {speed}, distance {distance}, airborne {airborne}, tilt {}",
                o.get(20)
            );
            if kind == gr2_cones::KIND {
                assert!(inverted && airborne > 1.);
                assert_eq!(o.raw[29], 0);
                assert!(o.get(20).abs() > std::f32::consts::FRAC_PI_2);
                assert_eq!(w.scenery_penalty_ticks[0], 0);
            }
            (peak, speed, distance)
        };
        let bollard = drive(KIND);
        let gr1 = drive(36);
        let cone = drive(gr2_cones::KIND);
        assert!(cone.0 > bollard.0 && cone.0 < 0.2);
        assert!(cone.1 < bollard.1 && cone.1 > bollard.1 - 1.);
        assert!(cone.2 > gr1.2 && cone.2 > 10.);
    }

    #[test]
    fn bollard_contacts_yield_from_every_direction_without_stacking_impulses() {
        for angle in [0f32, 0.8, 1.6, 3.2, 4.7] {
            let w = world(1);
            let mut v = w.cars[0].clone();
            let velocity = [30. * angle.sin(), 0., 30. * angle.cos()];
            v.state.set_vec(0x64, velocity);
            for _ in 0..100 {
                contact(&mut v, &w.objects[6]);
            }
            assert_eq!(v.state.vec(0x64), [velocity[0], 0.1, velocity[2]]);
            assert_eq!(v.state.vec(0x58), w.cars[0].state.vec(0x58));
            v.state.set_vec(0x58, [100., 5., 100.]);
            let before = v.clone();
            contact(&mut v, &w.objects[6]);
            assert_eq!(v, before, "airborne car above the stem");
        }
    }

    #[test]
    fn bollard_wheel_entry_lifts_the_struck_corner_and_does_not_repeat_while_covered() {
        for wheel in 0..4 {
            let mut w = world(1);
            let v = &mut w.cars[0];
            v.state.set(0xc4, 1.);
            let mut local = v.wheel(wheel);
            local[1] = -v.param(0x14);
            let center = add(v.state.vec(0x58), local);
            let radius = v.param(0x1c + 4 * wheel);
            w.objects[6].set_vec(
                4,
                [
                    center[0],
                    center[1],
                    center[2] + 0.32 + radius * 0.35 - 0.08,
                ],
            );
            // The bumper can already have folded the stem before the tyre arrives.
            w.objects[6].set(36, 1.48);
            let before = v.clone();
            wheel_contact(v, &w.objects[6]);
            assert_eq!(v.state.vec(0x64)[2], 30.);
            let at_wheel = add(v.state.vec(0x64), cross(local, v.state.vec(0x70)));
            assert!(
                at_wheel[1] > 0.6 && at_wheel[1] <= 1.10001,
                "wheel {wheel}: {at_wheel:?}"
            );
            for _ in 0..100 {
                wheel_contact(v, &w.objects[6]);
            }
            assert!(add(v.state.vec(0x64), cross(local, v.state.vec(0x70)))[1] <= 1.10001);
            assert!(v.state.vec(0x64)[1] <= 0.10001);
            let mut integrated = v.clone();
            crate::physics::vehicle::integrate_rotate(&mut integrated);
            let corner_height = |car: &Vehicle, i: usize| {
                let p = car.wheel(i);
                car.state.vec(0x58)[1] + (0..3).map(|a| car.basis(a)[1] * p[a]).sum::<f32>()
            };
            assert!(corner_height(&integrated, wheel) > corner_height(&before, wheel));
            assert!(
                corner_height(&integrated, wheel) - corner_height(&before, wheel)
                    > corner_height(&integrated, wheel ^ 1) - corner_height(&before, wheel ^ 1)
            );
            v.state.set_vec(0x64, [0.; 3]);
            v.state.set_vec(0x70, [0.; 3]);
            let parked = v.clone();
            wheel_contact(v, &w.objects[6]);
            assert_eq!(v, &parked);
        }
    }

    #[test]
    fn bollard_wheel_strike_gives_a_small_visible_lift_without_losing_speed() {
        let mut w = world(1);
        let wheel = w.cars[0].wheel(0);
        w.objects[6].set_vec(4, [100. + wheel[0], 0., 106.]);
        let mut clear = w.clone();
        clear.objects[6].raw[0] = 0;
        let mut lift = 0f32;
        let mut opposite_lift = 0f32;
        let mut speed_loss = 0f32;
        for _ in 0..80 {
            step::advance(&mut w, &[[true, false, false, false]]).unwrap();
            step::advance(&mut clear, &[[true, false, false, false]]).unwrap();
            for (i, peak) in [(0, &mut lift), (1, &mut opposite_lift)] {
                let height = |car: &Vehicle| {
                    let wheel = car.wheel(i);
                    car.state.vec(0x58)[1] + (0..3).map(|a| car.basis(a)[1] * wheel[a]).sum::<f32>()
                };
                *peak = peak.max(height(&w.cars[0]) - height(&clear.cars[0]));
            }
            speed_loss =
                speed_loss.max(clear.cars[0].state.vec(0x64)[2] - w.cars[0].state.vec(0x64)[2]);
        }
        println!("wheel lift={lift:.4}, opposite={opposite_lift:.4}, speed loss={speed_loss:.4}");
        assert!(lift > 0.025 && lift < 0.2, "wheel lift {lift}");
        assert!(
            lift > opposite_lift + 0.01,
            "struck {lift}, opposite {opposite_lift}"
        );
        assert!(speed_loss < 1.);
    }

    #[test]
    fn dense_bollards_keep_speed_and_lift_much_less_than_a_sunk_tyre() {
        let mut w = world(1);
        let rest = w.cars[0].param(0x14);
        w.cars[0].state.set_vec(0x58, [100., rest, 94.]);
        let mut tyre = w.clone();
        tyre.objects[6].raw[0] = 172;
        let mut clear = w.clone();
        clear.objects[6].raw[0] = 0;
        for i in 1..16 {
            let mut o = w.objects[6].clone();
            o.set_vec(4, [100., 0., 100. + i as f32 * 0.6]);
            w.objects.push(o);
        }
        let rest = w.cars[0].param(0x14);
        let mut peak = rest;
        let mut tyre_peak = rest;
        let mut bend = 0f32;
        let mut extra_height = 0f32;
        for _ in 0..100 {
            for world in [&mut w, &mut clear, &mut tyre] {
                step::advance(world, &[[true, false, false, false]]).unwrap();
            }
            peak = peak.max(w.cars[0].state.vec(0x58)[1]);
            tyre_peak = tyre_peak.max(tyre.cars[0].state.vec(0x58)[1]);
            bend = bend.max(w.objects[6].get(36));
            extra_height =
                extra_height.max(w.cars[0].state.vec(0x58)[1] - clear.cars[0].state.vec(0x58)[1]);
        }
        assert!(bend > 1., "marker did not fold: {bend}");
        assert!(
            extra_height > 0. && peak < rest + 0.2,
            "bollard lift: {}",
            peak - rest
        );
        assert!(tyre_peak > peak + 0.3, "tyre {tyre_peak}, bollard {peak}");
        let speed = w.cars[0].state.vec(0x64)[2];
        let clear_speed = clear.cars[0].state.vec(0x64)[2];
        assert!(
            speed > clear_speed * 0.95,
            "bollards {speed}, clear {clear_speed}"
        );
    }
}
