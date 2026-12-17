//! Lightweight GR2 markers. Integrate once per world tick, independently of
//! GR1's per-car sliding cadence. The scene observes the base, not the centroid.
use super::{
    bollards,
    math::*,
    objects,
    records::{ObjectRecord, Vehicle},
    world::World,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub(super) const KIND: u8 = 174;
const DT: f32 = 0.01;
const CENTER: f32 = 0.35;
const HEIGHT: f32 = 1.19763;
const FOOT: f32 = 0.48;
const TIP: f32 = 0.055 * (2. * FOOT);

// 4 base, 16 horizontal fall direction with tilt in Y, 29 awake,
// 30 contact holdoff, 32 tumble rate, 36 centroid velocity, 48 foot radius.
pub fn init(o: &mut ObjectRecord) {
    o.raw[28] = 1;
    o.set(32, 0.);
    o.set(48, FOOT);
}

pub(super) fn valid(o: &ObjectRecord, template: &ObjectRecord) -> bool {
    o.raw[28] == 1
        && o.raw[29] <= 1
        && o.raw[30] <= 20
        && (o.get(16).hypot(o.get(24)) - 1.).abs() < 0.001
        && o.get(20).abs() <= TAU
        && o.get(32).abs() <= 30.
        && o.vec(36).iter().all(|v| v.abs() < 1000.)
        && o.u32(48) == template.u32(48)
}

fn up([x, angle, z]: V3) -> V3 {
    [x * sin(angle), cos(angle), z * sin(angle)]
}

pub(super) fn strike(v: &mut Vehicle, w: &mut World, o: &mut ObjectRecord) {
    if o.raw[30] != 0 {
        return;
    }
    let axis = up(o.vec(16));
    let delta = sub(o.vec(4), v.state.vec(0x58));
    let dims = v.definition.vec(0x10);
    // Test the wide rubber foot and the tapered stem against the tilted car.
    if ![(0.08, FOOT, 0.08), (0.5, 0.30, 0.35), (1., 0.13, 0.2)]
        .iter()
        .any(|&(h, r, half)| {
            let d = add(delta, scale(axis, h));
            (0..3).all(|i| {
                let k = xyz(axis, v.basis(i)).abs().min(1.);
                xyz(d, v.basis(i)).abs() <= dims[i] + half * k + r * sqrt(1. - k * k)
            })
        })
    {
        return;
    }
    let mut velocity = v.state.vec(0x64);
    let speed = velocity[0].hypot(velocity[2]);
    if speed < 0.1 {
        return;
    }
    let forward = [velocity[0] / speed, 0., velocity[2] / speed];
    let closing = speed - xyz(o.vec(36), forward);
    if closing < 0.1 || xyz(delta, forward) < -0.5 {
        return;
    }

    // Glancing blows send the marker out to the side of the car.
    let side = [forward[2], 0., -forward[0]];
    let offset = xyz(delta, side);
    let glance = (offset / dims[0]).clamp(-1., 1.);
    let direction = add(forward, scale(side, glance * 0.65));
    let direction = divide(direction, sqrt(xyz(direction, direction)));
    let launch = (speed * 0.85).clamp(1.5, 42.);
    let mut toss = scale(direction, launch);
    toss[1] = (closing * 0.25).clamp(0.7, 7.);
    // Tip over the nearer edge of the square foot, so a resting cone
    // lies on an edge instead of balancing on one corner. A second strike
    // preserves the existing plane of a fallen cone.
    let mut pose = o.vec(16);
    let across = [pose[2], 0., -pose[0]];
    if pose[1] == 0. && xyz(across, direction).abs() > xyz(pose, direction).abs() {
        pose = across;
    }
    // The base edge must rise with the launch. Faster rotation would
    // immediately drive a corner into the road and kill the flight.
    let spin = (toss[1] * 1.35).copysign(xyz(pose, direction));
    o.set_vec(16, pose);
    o.set_vec(36, toss);
    o.set(32, spin);
    o.raw[29] = 1;
    o.raw[30] = 20;

    // The bumper carries the cone away before a wheel can reach its foot.
    // Apply a single soft kick on the struck side, with a little speed loss.
    let drag = (closing * 0.006).min(0.24);
    velocity = sub(velocity, scale(forward, drag));
    velocity[1] += (closing * 0.012)
        .min(0.15)
        .min((0.15 - velocity[1]).max(0.));
    v.state.set_vec(0x64, velocity);
    if offset.abs() > 0.35 * dims[0] {
        let wheel = (0..4)
            .min_by(|&a, &b| {
                let distance = |i| {
                    let d = sub(delta, bollards::wheel_lever(v, i));
                    xyz(d, d)
                };
                distance(a).total_cmp(&distance(b))
            })
            .unwrap();
        let lever = bollards::wheel_lever(v, wheel);
        let rising = add(velocity, cross(lever, v.state.vec(0x70)))[1];
        let lift = ((closing * 0.16).min(1.65) - rising).clamp(0., 1.65);
        if lift > 0. {
            bollards::kick(v, lever, lift, 0.15);
            w.bollard_wheels[w.contact_car] |= 1 << wheel;
        }
    }
}

pub fn update(w: &mut World) {
    for id in w.objects.moving() {
        let o = &w.objects[id];
        if o.raw[0] != KIND || o.raw[29] == 0 {
            continue;
        }
        let mut o = o.clone();
        o.raw[30] = o.raw[30].saturating_sub(1);
        let mut pose = o.vec(16);
        let mut spin = o.get(32);
        let mut velocity = scale(o.vec(36), 0.995);
        velocity[1] -= 15. * DT;
        let mut center = add(add(o.vec(4), scale(up(pose), CENTER)), scale(velocity, DT));
        pose[1] = (pose[1] + spin * DT + PI).rem_euclid(TAU) - PI;

        // A sphere at the heavy end handles walls, bridges and track edges.
        // Only the proxy uses the original cone dispatch's mass/radius slots.
        let mut proxy = o.clone();
        proxy.set_vec(4, center);
        proxy.set_vec(36, velocity);
        proxy.set(32, 0.001);
        proxy.set(48, CENTER);
        objects::cone_contacts(w, id, &mut proxy);
        center = proxy.vec(4);
        velocity = proxy.vec(36);

        // Whichever end reaches the ground first supports the cone.
        let support = |pose: V3| {
            let axis = up(pose);
            let base = sub(center, scale(axis, CENTER));
            let tip = add(base, scale(axis, HEIGHT));
            let tilt = sin(pose[1]).abs();
            let floor = |p: V3, r: f32| w.heightmap.height(p, false) + r * tilt - p[1];
            floor(base, FOOT).max(floor(tip, TIP))
        };
        let mut depth = support(pose);
        if depth >= 0. {
            if velocity[1] < -1. {
                velocity[1] *= -0.32;
                spin *= 0.72;
            } else {
                velocity[1] = 0.;
                // Damped rocking toward either the base or the side. The
                // resting slope puts both the tip and base edge on the road.
                let side = FRAC_PI_2 + ((FOOT - TIP) / HEIGHT).atan();
                let target = if pose[1].abs() < (FOOT / CENTER).atan() {
                    0.
                } else {
                    side.copysign(pose[1])
                };
                let error = target - pose[1];
                spin = (spin + error * 1.6) * 0.82;
                if error.abs() < 0.015 && spin.abs() < 0.3 {
                    pose[1] = target;
                    spin = 0.;
                    depth = support(pose);
                }
            }
            velocity[0] *= 0.91;
            velocity[2] *= 0.91;
            if spin == 0. && xyz(velocity, velocity) < 0.01 && o.raw[30] == 0 {
                velocity = [0.; 3];
                o.raw[29] = 0;
            }
            center[1] += depth;
        }
        o.set_vec(4, sub(center, scale(up(pose), CENTER)));
        o.set_vec(16, pose);
        o.set(32, spin);
        o.set_vec(36, velocity);
        w.objects.contact_records()[id] = o;
    }
}
