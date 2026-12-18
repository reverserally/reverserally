//! Ordered vehicle stages from the active AI/pit-limiter successor.
use super::{controls::Drive, math::*, records::Vehicle, surfaces, world::World};
use anyhow::{Result, ensure};

pub(super) const COOLDOWN_SPEED: f32 = 10.;
/// How far the body contact settles into level ground with the car at rest.
/// Only the collision box holds a car up (wheels carry no weight), so its
/// origin rests at the box's half-height minus this above the ground.
pub const REST_SINK: f32 = 0.035_666;

pub fn allocate(w: &mut World, kind: u8, lifetime: u8, position: V3, velocity: V3) {
    let p = &mut w.particles[w.ring];
    p.raw[0] = kind;
    p.raw[1] = lifetime;
    p.set_vec(4, position);
    p.set_vec(16, velocity);
    w.ring = (w.ring + 1) % w.particles.len();
}
pub fn righting(v: &mut Vehicle) -> bool {
    let up = v.basis(1);
    if up[1] < -0.7 {
        v.state.set_u32(0xc, 1000);
    }
    let active = v.state.u32(0xc) as i32 >= 1000;
    if active {
        let x = -up[2];
        let z = up[0];
        let length = sqrt((x * x + 0.0) + z * z);
        let direction = if length <= 0.001 {
            v.basis(2)
        } else {
            [x / length, 0.0 / length, z / length]
        };
        v.state.set_vec(0x70, sub(v.state.vec(0x70), direction));
        if up[1] > 0.0 {
            v.state.set_u32(0xc, 0);
        }
    }
    active
}
pub fn feedback(v: &mut Vehicle, w: &mut World, steering: f32) -> f32 {
    let damage = v.state.u16(0xe2);
    let steering = ((w.rng.take() * 4.0 - 2.0) * f32::from(damage)) * (1.0 / 65536.0) + steering;
    let drive = v.state.get(0xa0);
    let rate = (if drive > 0.0 {
        drive * 4.0 + 50.0
    } else {
        50.0 - drive * 4.0
    }) / v.param(0xa8);
    if damage < 5000 {
        v.state.raw[3] = 10;
    } else if v.state.raw[3] == 0 {
        allocate(
            w,
            0,
            100,
            sub(v.state.vec(0x58), scale(v.basis(2), v.param(0x18))),
            v.state.vec(0x64),
        );
        let interval = ((w.rng.take() * 4.0 + 2.0) * 655350.0) / (f32::from(damage) * rate);
        v.state.raw[3] = (interval as i64 & 255) as u8;
    } else {
        v.state.raw[3] -= 1;
    }
    steering
}
pub fn impact(v: &mut Vehicle, w: &mut World, strength: f32, lever: V3, radial: bool) {
    impact_with_damage(v, w, strength, lever, radial, w.settings.damage);
}
pub fn car_impact(v: &mut Vehicle, w: &mut World, strength: f32, lever: V3, radial: bool) {
    let damage = w.settings.collision_damage(w.settings.car_collision_damage);
    impact_with_damage(v, w, strength, lever, radial, damage);
}
pub fn scenery_impact(v: &mut Vehicle, w: &mut World, strength: f32, lever: V3, radial: bool) {
    let damage = w
        .settings
        .collision_damage(w.settings.scenery_collision_damage);
    impact_with_damage(v, w, strength, lever, radial, damage);
}
#[expect(clippy::assign_op_pattern, reason = "preserve reference addend order")]
fn impact_with_damage(
    v: &mut Vehicle,
    w: &mut World,
    strength: f32,
    lever: V3,
    radial: bool,
    damage: u8,
) {
    if strength > 50.0 {
        w.impact = ((strength - 50.0) * v.state.get(0xc8)) * 10000.0 + w.impact;
        let lifetime = (50 - (5000.0 / (strength + 50.0)) as i32) as u8;
        let position = if radial {
            sub(v.state.vec(0x58), lever)
        } else {
            add(v.state.vec(0x58), lever)
        };
        allocate(w, 2, lifetime, position, v.state.vec(0x64));
    }
    let scaled = f32::from(damage) * strength;
    if scaled > 5000.0 {
        v.state.set_u16(
            0xe2,
            (u64::from(v.state.u16(0xe2)) + (scaled as u64)).min(65535) as u16,
        );
        v.state.raw[3] = 0;
    }
}
fn coast(u: f32) -> f32 {
    if u * 9.9 > 0.5 {
        u * 0.9 - 0.5
    } else if u * 9.9 > -0.5 {
        u * -9.0
    } else {
        u * 0.9 + 0.5
    }
}
pub struct ForceOutput {
    pub speed: f32,
    pub recovery: bool,
    pub ai: Option<(i32, f32)>,
    pub braking: bool,
}
fn steering_turn(is_ai: bool, speed: f32, forward_speed: f32, steering: f32) -> f32 {
    let side = (speed * speed - forward_speed * forward_speed) * 0.2;
    let direction = (side + forward_speed) / (side + 5.0);
    let mut turn = if direction < -1.0 {
        -steering
    } else if 1.0 > direction {
        direction * steering
    } else {
        steering
    };
    // 408fd3..408fde: AI steering describes the desired nose direction.
    // Undo the reverse steering response for AI only; human controls retain it.
    if is_ai && direction < 0.0 {
        turn = -turn;
    }
    turn
}

pub fn before_world(
    v: &mut Vehicle,
    w: &mut World,
    keys: impl Into<Drive>,
    mut controller: impl FnMut(&mut Vehicle, &mut World) -> Result<(i32, f32)>,
) -> Result<ForceOutput> {
    let recovery = righting(v);
    // Terminal damage holds a retired car still: no controls, brakes on.
    let retired = w.settings.retires(v.state.u16(0xe0), v.state.u16(0xe2));
    let keys = if recovery || retired {
        Drive::default()
    } else {
        keys.into()
    };
    let mut velocity = v.state.vec(0x64);
    let mut omega = v.state.vec(0x70);
    let speed = sqrt(xyz(velocity, velocity));
    let [right, up, forward] = std::array::from_fn(|i| v.basis(i));
    let u = xyz(velocity, forward);
    let mut fuel = v.state.u16(0xe0);
    let mass =
        (f32::from(fuel) * f32::from(w.settings.fuel_mass)) * (1.0 / 65536.0) + v.param(0xb0);
    let rotation = 1200.0 / (mass + 200.0);
    v.state.set(0xc8, mass);
    v.state.set(0xc4, rotation);
    let mut loads: [f32; 4] = std::array::from_fn(|i| v.state.get(0xa4 + 4 * i));
    let total = ((loads[0] + loads[1]) + loads[2]) + loads[3] + v.state.get(0xb4);
    if total > 1e-6 {
        v.state.set(0xb8, v.state.get(0xb8) / total);
    }
    v.state.set(0xb4, v.param(0x48) * v.state.get(0xb4));
    let wet_tyres = w.tyres[w.contact_car].wet;
    let mut tyre_water = 0.;
    // The crew reads the line from these samples; strategy adds none.
    let limited = v.state.raw[0xd8] != 0;
    let (mut line_deficit, mut paved) = (0., 0);
    w.tyre_strategy[w.contact_car].observe_lap(v.state.u16(0xd4), w.tick);
    for (i, load) in loads.iter_mut().enumerate() {
        let p = v.point(i);
        let x = (p[0] / w.drawing.cell) as i32;
        let z = (p[2] / w.drawing.cell) as i32;
        let m = w.material[z.clamp(0, w.surface_side() as i32 - 1) as usize * w.surface_side()
            + x.clamp(0, w.surface_side() as i32 - 1) as usize];
        let flag = v.state.raw[0xe4 + i];
        ensure!(flag <= 3, "Invalid wheel flag");
        let grip = match flag {
            2 => v.param(0x30),
            3 => v.param(0x50),
            _ => surfaces::coefficient(&v.definition, m, 0x2c)?,
        };
        *load *= grip;
        // Skip even the multiplication in dry conditions to preserve dry bits.
        let mut wetness = 0.;
        if w.wetness > 0. {
            let surface = w.local_water.surface(w.contact_car, i, m, flag);
            wetness = w.local_water.sample(surface, p, w.wetness);
            if surface == 0 {
                line_deficit += w.wetness - wetness;
                paved += 1;
            }
            w.local_water.dry(
                surface,
                p,
                w.wetness,
                (velocity[0] * velocity[0] + velocity[2] * velocity[2]).sqrt(),
                *load,
                // IDs are the captured roster, including retired cars. The car
                // vector can be temporarily taken out during native stepping.
                w.ids.len(),
            );
        }
        tyre_water += wetness * 0.25;
        if wet_tyres || w.wetness > 0. {
            *load *= super::tyres::grip(wet_tyres, m, flag, wetness);
        }
        v.state.set(0xa4 + i * 4, *load);
    }
    w.tyre_strategy[w.contact_car].observe_line(w.wetness, line_deficit, paved, limited);
    let mut condition = v.state.u16(0xde);
    let tyre = super::tyres::condition_grip(condition);
    let front = loads[0] + loads[1];
    let mut strength = ((front * 2.0 + v.state.get(0xb4)) * (v.param(0xb4) * tyre)) * 0.45 + 0.2;
    let mut budget = (((front + loads[2]) + loads[3]) + v.state.get(0xb4)) * tyre;
    let is_ai = v.state.u32(0x48) == 0;
    let (action, steering) = if is_ai {
        let skill = v.state.u32(0x4c);
        if skill > 100 {
            let scale = skill as f32 * 0.01;
            budget *= scale;
            strength *= scale;
        }
        let combined = budget + strength;
        let old = v.state.get(0xcc);
        v.state.set(
            0xcc,
            if combined > old * 2.0 {
                old * 0.02 + combined * 0.49
            } else {
                old * 0.98 + combined * 0.01
            },
        );
        if recovery && !retired {
            (1, 0.0)
        } else {
            controller(v, w)?
        }
    } else if !recovery && !retired && v.state.raw[1] != 0 {
        // Original: ignore all human controls while consuming the
        // countdown hold counter. Recovery bypasses this branch; AI uses byte
        // 1 as its route and must never enter it. Native neutral action is 0.
        v.state.raw[1] -= 1;
        (0, 0.0)
    } else {
        keys.commands()
    };
    let (action, steering) = if retired {
        (0, 0.0)
    } else {
        (action, steering)
    };
    let ai = is_ai.then_some((action, steering));
    fuel = fuel.saturating_sub(((f32::from(w.settings.fuel_use) * speed) / 100.0) as u16);
    v.state.set_u16(0xe0, fuel);
    let steering = feedback(v, w, steering);
    let mut drive = v.state.get(0xa0);
    let mut powered = false;
    if action > i32::from(is_ai) && v.state.raw[3] > 9 {
        let term = if fuel > 0 {
            // Preserve the native f32 operation order and full AI power.
            let power = if is_ai {
                1.0
            } else {
                (action - 1) as f32 / 99.0
            };
            ((power * 14710.0 / 100.0) * v.param(0xa4)) / mass
        } else {
            14.71
        };
        drive = sqrt(term + drive * drive);
        powered = true;
    } else if action < 0 {
        // Only the offset scales while braking forward.
        let brake = if is_ai { 1.0 } else { -action as f32 / 100.0 };
        if u * 9.25 > 2.0 {
            drive = u * 0.25 - brake * 2.0;
        } else if v.state.raw[3] > 9 {
            drive = -sqrt(drive * drive + (brake * 1471.0) / 100.0);
            powered = true;
        } else {
            drive = coast(u);
        }
    } else if (is_ai || retired) && action == 0 {
        drive = if u * 9.25 > 2.0 {
            u * 0.25 - 2.0
        } else if u * 9.25 > -2.0 {
            u * -9.0
        } else {
            u * 0.25 + 2.0
        };
    } else {
        drive = coast(u);
    }
    let scenery_limited = w.scenery_penalty_ticks[w.contact_car] > 0;
    let rolling_limited = super::rolling_start::limited(w);
    let cooldown = is_ai && v.state.raw[2] == 2;
    let mut drive_limit = super::slipstream::drive_limit(v, w);
    if v.state.raw[0xd8] == 1 {
        drive_limit = drive_limit.min(15.);
    }
    if scenery_limited {
        drive_limit = drive_limit.min(super::scenery_penalty::SPEED_LIMIT);
    }
    if rolling_limited {
        drive_limit = drive_limit.min(super::rolling_start::SPEED_LIMIT);
    }
    if cooldown && w.gr2_ai.is_none() {
        drive_limit = drive_limit.min(COOLDOWN_SPEED);
    }
    drive = drive.max(-drive_limit).min(drive_limit);
    if (scenery_limited || rolling_limited || cooldown) && action >= i32::from(is_ai) {
        // At normal traction, drive difference / 10 is longitudinal force.
        // Automatic cruising uses at most half the grip budget, leaving room
        // for steering. Explicit braking and genuine lateral slip stay native.
        let difference = budget * 5.;
        drive = drive.clamp(u - difference, u + difference);
    }
    let lateral = -yxz(velocity, right);
    let difference = drive - u;
    let mut sliding = (difference * 0.1 + u) * v.param(0xac);
    if sliding < 0.0 {
        sliding = -sliding;
    }
    let mut impulse = 0.0;
    let mut lam = 1.0;
    if budget > 0.0001 {
        let squared = difference * difference;
        let side = lateral * lateral;
        let limit = budget * budget;
        if (side / (sliding + 1.0)) / (sliding + 1.0) + (squared / 10.0) / 10.0 > limit {
            lam = 2.0;
            let mut size = 0.25;
            loop {
                let force = (squared / (lam + 9.0)) / (lam + 9.0)
                    + (side / (lam + sliding)) / (lam + sliding);
                let factor = size * lam;
                lam = if force > limit {
                    lam / (1.0 - factor)
                } else {
                    lam / (factor + 1.0)
                };
                size *= 0.5;
                if size <= 0.0001 {
                    break;
                }
            }
        }
        let du = difference / (lam + 9.0);
        impulse = lateral / (lam + sliding);
        let slip = (lam - 1.0) * 0.1;
        drive -= du * 9.0;
        let mut magnitude = (slip * impulse) / budget;
        if impulse <= 0.0 {
            magnitude = -magnitude;
        }
        v.state.set(0xbc, if powered { magnitude } else { slip });
        v.state.set(0xc0, slip);
        let mut rate = (((f32::from(w.settings.tyre_wear) * 0.00002)
            * sqrt(v.state.get(0xbc) + slip))
            * budget)
            * budget;
        w.tyre_strategy[w.contact_car].observe_wear(rate, limited);
        if wet_tyres {
            rate *= super::tyres::wear(true, tyre_water);
        }
        condition = (f32::from(condition) / (rate + 1.0)) as u16;
        v.state.set_u16(0xde, condition);
        omega = add(
            omega,
            scale(
                scale(
                    sub(scale(right, du), scale(forward, impulse)),
                    v.state.get(0xb8),
                ),
                rotation,
            ),
        );
        velocity = add(velocity, add(scale(forward, du), scale(right, impulse)));
    } else {
        v.state.set(0xbc, 0.0);
        v.state.set(0xc0, 0.0);
    }
    v.state.set(0xa0, drive);
    if speed < 5.0 {
        impulse *= speed / 5.0;
    }
    let turn = steering_turn(is_ai, speed, u, steering);
    let yaw = (((turn * strength) * 2.0 + impulse) * 5.0) * rotation / (15.0 - rotation);
    omega = add(omega, scale(up, yaw));
    let damp = yxz(omega, up) * (0.08 - rotation / 15.0);
    omega = add(omega, sub(scale(up, damp), scale(omega, 0.08)));
    v.state.set_vec(0x64, velocity);
    v.state.set_vec(0x70, omega);
    Ok(ForceOutput {
        speed,
        recovery,
        ai,
        braking: if is_ai || retired {
            action <= 0
        } else {
            keys.0[1] > 10
        },
    })
}
pub fn integrate_rotate(v: &mut Vehicle) {
    v.state.set_vec(
        0x58,
        add(v.state.vec(0x58), divide(v.state.vec(0x64), 100.0)),
    );
    let omega = v.state.vec(0x70);
    let norm = sqrt(xyz(omega, omega));
    if norm <= 0.0001 {
        return;
    }
    let [x, y, z] = divide(omega, norm);
    let angle = norm / 100.0;
    let sine = sin(angle);
    let cosine = cos(angle);
    let one = 1.0 - cosine;
    let ox = one * x;
    let oy = one * y;
    let xx = x * ox + cosine;
    let xy = x * oy - z * sine;
    let xz = z * ox - y * sine;
    let yx = y * ox + z * sine;
    let yy = y * oy + cosine;
    let yz = z * oy + x * sine;
    let zx = z * ox + y * sine;
    let zy = z * oy - x * sine;
    let zz = (one * z) * z + cosine;
    for i in 0..3 {
        let [a, b, c] = v.basis(i);
        v.state.set_vec(
            0x7c + 12 * i,
            [
                (b * yx + a * xx) + c * xz,
                (b * yy + a * xy) + c * yz,
                (b * zy + a * zx) + c * zz,
            ],
        );
    }
}

#[expect(
    clippy::assign_op_pattern,
    reason = "preserve reference multiply operand order"
)]
pub fn aero_points(v: &mut Vehicle, w: &mut World, entry_speed: f32) -> Result<()> {
    let water = w.water;
    let half = v.param(0x14);
    let ground = w.heightmap.query(v.state.vec(0x58))?.0;
    let mut speed = entry_speed;
    let pos = v.state.vec(0x58);
    if ground[1] < water && pos[1] - half <= water {
        if half + pos[1] > water {
            let q = (water - pos[1]) / half;
            let [r, u, f] = std::array::from_fn(|i| v.basis(i));
            let a = scale(r, (v.param(0x10) * v.param(0x10)) * r[1]);
            let b = scale(u, (half * half) * u[1]);
            let c = scale(f, (v.param(0x18) * v.param(0x18)) * f[1]);
            let support = add(add(a, b), c);
            let length = sqrt(xyz(support, support)) + 0.001;
            let x = support[0] / length;
            let z = -(support[2] / length);
            let mut vel = v.state.vec(0x64);
            let lift = ((xyz(vel, vel) * (((1.0 - q * q) * 8.0) * v.param(0x9c)))
                / v.state.get(0xc8))
                / 100.0;
            let zero = lift * 0.0;
            let rotation = v.state.get(0xc4);
            v.state.set_vec(
                0x70,
                add(
                    v.state.vec(0x70),
                    [
                        (z * lift) * rotation,
                        zero * rotation,
                        (x * lift) * rotation,
                    ],
                ),
            );
            vel = add(vel, [zero, lift, zero]);
            v.state.set_vec(0x64, vel);
            if f32::from(v.state.raw[8]) * lift > 1.5 {
                let position = [pos[0], water, pos[2]];
                let velocity = [vel[0], (lift * 30.0) * w.rng.take(), vel[2]];
                allocate(w, 1, 100, position, velocity);
                v.state.raw[8] = 0;
            } else {
                v.state.raw[8] = v.state.raw[8].wrapping_add(1);
            }
            speed = (q * 4.0 + 5.0) * speed;
        } else {
            speed *= 9.0;
        }
        v.state.raw[4..8].fill(0);
        w.counters.fill(0);
    }
    let factor = (speed / v.state.get(0xc8)) / 100.0;
    let reduction = if speed == entry_speed {
        super::slipstream::reduction(v, w)
    } else {
        0. // Water resistance is not aerodynamic drag.
    };
    let coefficient = if reduction > 0. {
        v.param(0x9c) * (1. - reduction)
    } else {
        v.param(0x9c)
    };
    let drag = scale(v.state.vec(0x64), coefficient);
    let down = scale(v.basis(1), v.param(0xa0));
    v.state.set_vec(
        0x64,
        add(
            v.state.vec(0x64),
            sub([0.0, -0.2, 0.0], scale(add(down, drag), factor)),
        ),
    );
    for i in 0..4 {
        let local = v.wheel(i);
        let mut p = add(
            add(
                add(scale(v.basis(0), local[0]), pos),
                scale(v.basis(1), local[1]),
            ),
            scale(v.basis(2), local[2]),
        );
        p[1] = 0.0;
        v.set_point(i, p);
        v.state.set(0xa4 + 4 * i, 0.0);
    }
    v.state.set(0xb4, 0.0);
    v.state.set(0xb8, 0.0);
    v.state.set(0xd0, 1.0 - 3.0 / (entry_speed + 3.0));
    Ok(())
}

pub fn contact(v: &mut Vehicle, w: &mut World, slowdown: f32) -> Result<(f32, f32, bool)> {
    let (ground, normal) = w.heightmap.query(v.state.vec(0x58))?;
    ensure!(
        normal.iter().all(|x| x.is_finite()) && normal[1] > 0.0,
        "Finite upward heightmap normal required"
    );
    let [right, up, forward] = std::array::from_fn(|i| v.basis(i));
    let dims = v.definition.vec(0x10);
    let origin = sub(ground, scale(normal, 10.0));
    let relative = sub(v.state.vec(0x58), origin);
    let mut local = [
        yxz(right, normal) * dims[0],
        yxz(up, normal) * dims[1],
        yxz(forward, normal) * dims[2],
    ];
    let norm = sqrt(yxz(local, local));
    local = std::array::from_fn(|i| (-local[i] / norm) * dims[i]);
    let support = add(
        add(scale(right, local[0]), scale(up, local[1])),
        scale(forward, local[2]),
    );
    let offset = add(sub(support, scale(normal, 10.0)), relative);
    let pv = add(v.state.vec(0x64), cross(support, v.state.vec(0x70)));
    let inward = -yxz(pv, normal);
    let penetration = -yxz(offset, normal);
    let stiffness = ((0.03 - 1.0) * penetration) * 0.03 * 100.0;
    let force_normal = inward * 0.3 - stiffness;
    let active = penetration > 0.0 && force_normal > 0.0;
    if active {
        v.state.set_vec(
            0x58,
            add(v.state.vec(0x58), scale(normal, penetration * 0.03)),
        );
        let mut tangent = sub(scale(normal.map(|x| -x), inward), pv);
        let length = sqrt(yxz(tangent, tangent));
        let root = sqrt(force_normal * 0.2);
        let cap = root * (v.state.get(0xd0) * slowdown);
        if length > cap {
            tangent = scale(tangent, cap / length);
        }
        let force = add(scale(normal, force_normal), tangent);
        let lever = sub(support, scale(up, yxz(up, support) * 0.8));
        let norm_force = yxz(force, force);
        let perpendicular = sub(
            lever,
            scale(force, yxz(force, lever) / (norm_force + 0.0001)),
        );
        let effective = 1.0 / (yxz(perpendicular, perpendicular) * v.state.get(0xc4) + 1.0);
        v.state.set_vec(
            0x70,
            add(
                v.state.vec(0x70),
                scale(cross(force, lever), v.state.get(0xc4) * effective),
            ),
        );
        v.state
            .set_vec(0x64, add(v.state.vec(0x64), scale(force, effective)));
        impact(v, w, (norm_force * effective) * effective, lever, false);
        let load = yxz(up, normal) * (effective * root);
        if load > 0.0 {
            let front = ((yxz(forward, lever) / dims[2] + 1.0) * 0.5).clamp(0.0, 1.0);
            let fraction = ((yxz(right, lever) / dims[0] + 1.0) * 0.5).clamp(0.0, 1.0);
            let a = front * load;
            let b = (1.0 - front) * load;
            for (i, l) in [
                a * fraction,
                (1.0 - fraction) * a,
                b * fraction,
                b * (1.0 - fraction),
            ]
            .into_iter()
            .enumerate()
            {
                v.state.set(0xa4 + i * 4, l);
            }
            v.state.set(0xb8, 0.0 - xyz(up, lever) * load);
        }
    }
    let plane = add(scale(normal, 10.0), origin);
    for i in 0..4 {
        let mut p = v.point(i);
        let height = (((plane[2] - p[2]) * normal[2] + (plane[0] - p[0]) * normal[0]) / normal[1])
            + plane[1];
        if height > p[1] {
            p[1] = height;
            v.set_point(i, p);
            v.state.raw[0xe4 + i] = 1;
        }
    }
    Ok((penetration, force_normal, active))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analog_forces_match_reference() {
        use super::super::controls::encode;
        // The original input and force block, with SDL returning the first
        // signed axis counts for each percentage. Hash the three outputs
        // below, in order, as little-endian f32 bits. No renderer or AI.
        #[derive(serde::Deserialize)]
        struct Reference {
            cases: Vec<(f32, String)>,
        }
        let reference: Reference = serde_json::from_str(include_str!(
            "../../../../fixtures/native-analog-forces-v1.json"
        ))
        .unwrap();
        let mut world = super::super::tyres::tests::world(1);
        world.settings.fuel_mass = 0;
        world.settings.fuel_use = 0;
        let mut car = world.cars[0].clone();
        car.state = Default::default();
        car.state.set_u32(0x48, 273);
        car.state.set_vec(0x7c, [1., 0., 0.]);
        car.state.set_vec(0x88, [0., 1., 0.]);
        car.state.set_vec(0x94, [0., 0., 1.]);
        car.state.set_u16(0xe0, 50000);
        car.state.set_u16(0xde, u16::MAX);
        car.definition.set(0xa4, 100.);
        car.definition.set(0xa8, 100.);
        car.definition.set(0xac, 1.);
        car.definition.set(0xb0, 1000.);
        // Rear grip keeps the tyres below saturation. No front load gives
        // the probe's steering strength of 0.2, with rotation factor 1.
        car.state.set(0xac, 100.);
        car.state.raw[0xe6] = 2;
        car.definition.set(0x30, 1.);
        for (speed, expected) in reference.cases {
            let mut bytes = Vec::new();
            for net in -100_i32..=100 {
                let positive = net.max(0) as u8;
                let negative = (-net).max(0) as u8;
                let input =
                    Drive::decode([positive, negative, positive, negative].map(encode)).unwrap();
                let mut v = car.clone();
                v.state.set(0xa0, speed);
                v.state.set(0x6c, speed);
                before_world(&mut v, &mut world, input, |_, _| unreachable!()).unwrap();
                for offset in [0x6c, 0x74, 0xa0] {
                    bytes.extend(v.state.get(offset).to_le_bytes());
                }
            }
            assert_eq!(
                crate::assets::sha256(&bytes),
                expected,
                "forward speed {speed}"
            );
        }
    }

    #[test]
    fn speed_governors_keep_cruising_tyres_from_spinning_and_preserve_real_slides() {
        for mode in ["scenery", "cooldown", "rolling"] {
            let cooldown = mode == "cooldown";
            for (sliding, braking) in [(false, false), (true, false), (false, true)] {
                let mut w = super::super::tyres::tests::world(1);
                w.material.fill(1);
                w.hotlap = mode == "scenery";
                w.scenery_penalty_ticks[0] = if w.hotlap { 199 } else { 0 };
                if mode == "rolling" {
                    let track = crate::assets::track::Track::decode(include_bytes!(
                        "../../../../assets/tracks/RR/kaward.trk"
                    ))
                    .unwrap();
                    assert!(
                        super::super::rolling_start::RollingStart::configure(&mut w, &track, &[0])
                            .unwrap()
                    );
                }
                let mut v = w.cars[0].clone();
                let limit = match mode {
                    "cooldown" => 10.,
                    "rolling" => 18.,
                    _ => 15.,
                };
                let speed = if cooldown { 9.7 } else { limit };
                v.state.set_vec(0x7c, [1., 0., 0.]);
                v.state.set_vec(0x88, [0., 1., 0.]);
                v.state.set_vec(0x94, [0., 0., 1.]);
                v.state
                    .set_vec(0x64, [if sliding { 10. } else { 0. }, 0., speed]);
                v.state.set_vec(0x70, [0.; 3]);
                v.state.set(0xa0, speed);
                v.state.set(0xb4, 0.);
                v.state.set_u16(0xe0, u16::MAX);
                v.state.raw[3] = 10;
                v.state.raw[2] = if cooldown { 2 } else { 0 };
                v.state.set_u32(0x48, u32::from(!cooldown));
                v.state.set_u32(0x4c, 100);
                for i in 0..4 {
                    v.state.set(0xa4 + i * 4, 0.1);
                    v.state.raw[0xe4 + i] = 0;
                }
                before_world(&mut v, &mut w, [!braking, braking, false, false], |_, _| {
                    Ok((if braking { 0 } else { 100 }, 0.))
                })
                .unwrap();
                if sliding || braking {
                    assert!(v.state.get(0xc0) > 0., "real slip, mode={mode}");
                } else {
                    assert_eq!(v.state.get(0xc0), 0., "cruise slip, mode={mode}");
                    assert!(v.state.get(0xa0) <= limit);
                }
            }
        }
    }

    #[test]
    fn terminal_damage_holds_a_retired_car_still_whoever_drives() {
        use super::super::world::{Settings, TERMINAL_DAMAGE_RAW};
        let rules = Settings {
            fuel_use: 50,
            damage: 50,
            terminal_damage: true,
            ..Default::default()
        };
        assert!(!rules.retires(1, TERMINAL_DAMAGE_RAW - 1));
        assert!(rules.retires(1, TERMINAL_DAMAGE_RAW));
        assert!(rules.retires(0, 0));
        // Without fuel use the tank never empties; without the rule nothing retires.
        assert!(
            !Settings {
                fuel_use: 0,
                ..rules
            }
            .retires(0, 0)
        );
        let off = Settings {
            terminal_damage: false,
            ..rules
        };
        assert!(!off.retires(0, u16::MAX));
        for (fuel, damage) in [(0, 0), (u16::MAX, TERMINAL_DAMAGE_RAW)] {
            for (ai, terminal) in [(false, true), (true, true), (false, false), (true, false)] {
                let mut w = super::super::tyres::tests::world(1);
                w.material.fill(1);
                w.settings = if terminal { rules } else { off };
                let mut v = w.cars[0].clone();
                v.state.set_vec(0x7c, [1., 0., 0.]);
                v.state.set_vec(0x88, [0., 1., 0.]);
                v.state.set_vec(0x94, [0., 0., 1.]);
                v.state.set_vec(0x64, [0., 0., 10.]);
                v.state.set_vec(0x70, [0.; 3]);
                v.state.set(0xa0, 10.);
                v.state.set(0xb4, 0.);
                v.state.set_u16(0xe0, fuel);
                v.state.set_u16(0xe2, damage);
                v.state.raw[1] = 0;
                v.state.raw[3] = 10;
                v.state.set_u32(0x48, u32::from(!ai));
                v.state.set_u32(0x4c, 100);
                for i in 0..4 {
                    v.state.set(0xa4 + i * 4, 0.1);
                    v.state.raw[0xe4 + i] = 0;
                }
                let mut asked = false;
                let output = before_world(&mut v, &mut w, [!ai, false, !ai, false], |_, _| {
                    asked = true;
                    Ok((100, 1.))
                })
                .unwrap();
                assert_eq!(asked, ai);
                let speed = v.state.vec(0x64)[2];
                if terminal {
                    assert!(output.braking && speed < 10., "ai={ai} fuel={fuel}");
                    assert_eq!(output.ai, ai.then_some((0, 0.)));
                } else {
                    // Heavy damage cuts the engine out now and then.
                    assert!(!output.braking && (damage > 0 || speed > 10.), "ai={ai}");
                    assert_eq!(output.ai, ai.then_some((100, 1.)));
                }
            }
        }
    }

    #[test]
    fn cars_rest_on_their_collision_box_less_the_rest_sink() {
        use crate::assets::{car, track::Track};
        use crate::physics::{records::ObjectRecord, step, world::Participant};
        let mut track =
            Track::decode(include_bytes!("../../../../assets/tracks/RR/kaward.trk")).unwrap();
        track.heights.fill(0);
        track.land.fill(1);
        track.water = 0;
        let general = car::decode_pack(include_bytes!(
            "../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(0);
        let participants = [Participant {
            id: crate::physics::world::IDS[0].into(),
            car: general,
            skill: None,
        }];
        // Box heights below, at and above the wheels' reach (-0.7).
        for half_height in [0.2, 0.6, 1.4] {
            let mut w =
                World::construct(&track, &participants, 0, Default::default(), 0, None, false)
                    .unwrap();
            w.objects = vec![ObjectRecord::default(); 6].into();
            let v = &mut w.cars[0];
            v.definition.set(0x14, half_height);
            v.state.set_vec(0x58, [40., half_height, 40.]);
            v.state.set_vec(0x7c, [1., 0., 0.]);
            v.state.set_vec(0x88, [0., 1., 0.]);
            v.state.set_vec(0x94, [0., 0., 1.]);
            v.state.set_vec(0x64, [0.; 3]);
            v.state.set_vec(0x70, [0.; 3]);
            for _ in 0..600 {
                step::advance(&mut w, &[[false; 4]]).unwrap();
            }
            let origin = w.cars[0].state.vec(0x58);
            let (ground, _) = w.heightmap.query(origin).unwrap();
            let rest = origin[1] - ground[1];
            assert!(
                (rest - (half_height - REST_SINK)).abs() < 1e-5,
                "box {half_height}: rests {rest} above the ground"
            );
        }
    }

    #[test]
    fn reverse_steering_preserves_turn_bits() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../fixtures/native-ai-reverse-steering-v1.json"
        ))
        .unwrap();
        for (index, case) in fixture["cases"].as_array().unwrap().iter().enumerate() {
            let float = |key: &str| f32::from_bits(case[key].as_u64().unwrap() as u32);
            let turn = steering_turn(
                case["ai"].as_bool().unwrap(),
                float("speed"),
                float("forward_speed"),
                float("steering"),
            );
            assert_eq!(turn.to_bits(), float("turn").to_bits(), "case {index}");
        }
    }
}
