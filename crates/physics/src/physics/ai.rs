//! Authored-route AI decisions; mutable decisions remain in the car record.
use super::{
    math::*,
    records::{PitRecord, Vehicle},
    world::World,
};
use anyhow::{Result, ensure};

/// Mandatory fuel-stop threshold at pit entry for the selected grid mode.
/// Race phase and remaining laps are checked by the caller.
pub fn fuel_pit_required(
    fuel: u16,
    fuel_use: u8,
    track_length: u32,
    extended_starting_grid: bool,
) -> bool {
    u32::from(fuel) < required_fuel(u32::from(fuel_use) * track_length, extended_starting_grid)
}

/// Laps a full tank lasts by the per-lap estimate pit planning uses, or
/// `None` when fuel is not used or the lap length is unknown.
pub fn laps_per_tank(fuel_use: u8, track_length: u32) -> Option<f32> {
    let per_lap = u32::from(fuel_use) * track_length;
    (per_lap > 0).then(|| f32::from(u16::MAX) / per_lap as f32)
}

/// Fuel below which a car must stop at its next pit opportunity.
pub(super) fn required_fuel(per_lap: u32, extended_starting_grid: bool) -> u32 {
    if extended_starting_grid {
        fuel_threshold(per_lap)
    } else {
        (per_lap as f32 * 1.8) as u32
    }
}

fn point(line: &[V3], index: i64) -> Result<V3> {
    ensure!(
        index >= 0 && (index as usize) < line.len(),
        "AI path cursor {index} out of range for {} points",
        line.len()
    );
    Ok(line[index as usize])
}
/// Read-only inputs used when considering another car. No handling state is copied.
pub trait Traffic {
    fn position(&self) -> V3;
    fn velocity(&self) -> V3;
    fn width(&self) -> f32;
    fn length(&self) -> f32;
}
impl Traffic for Vehicle {
    fn position(&self) -> V3 {
        self.state.vec(0x58)
    }
    fn velocity(&self) -> V3 {
        self.state.vec(0x64)
    }
    fn width(&self) -> f32 {
        self.param(0x10)
    }
    fn length(&self) -> f32 {
        self.param(0x18)
    }
}
#[derive(Clone, Copy, Default)]
pub struct Nearby {
    position: V3,
    velocity: V3,
    width: f32,
    length: f32,
}
impl Traffic for Nearby {
    fn position(&self) -> V3 {
        self.position
    }
    fn velocity(&self) -> V3 {
        self.velocity
    }
    fn width(&self) -> f32 {
        self.width
    }
    fn length(&self) -> f32 {
        self.length
    }
}
/// Whether car `slot` makes room for car `j`. Hotlap and qualifying cars drive
/// alone: every other car is a ghost to them. Cars that blue flags let pass
/// through each other drive as if the other were not there.
fn interacts(w: &World, slot: usize, j: usize) -> bool {
    j != slot && !w.hotlap && !w.ghost(slot) && !w.ghost(j) && !w.blue_flagged(slot, j)
}
/// Capture the current roster in stable order, including cars already integrated this tick.
pub fn nearby(cars: &[Vehicle]) -> [Nearby; super::world::MAX_DRIVERS] {
    std::array::from_fn(|slot| {
        cars.get(slot).map_or_else(Nearby::default, |car| Nearby {
            position: car.position(),
            velocity: car.velocity(),
            width: car.width(),
            length: car.length(),
        })
    })
}
fn avoidance(
    v: &mut Vehicle,
    cars: &[impl Traffic],
    slot: usize,
    horizon: f32,
    mut value: f32,
    w: &World,
) {
    let right = v.basis(0);
    let forward = v.basis(2);
    for (j, o) in cars.iter().enumerate() {
        if !interacts(w, slot, j) {
            continue;
        }
        let delta = sub(o.position(), v.state.vec(0x58));
        let vel = sub(o.velocity(), v.state.vec(0x64));
        let along = yxz(delta, forward);
        let extent = o.length() + (v.param(0x18) + 0.5);
        if extent > -along && extent > yxz(vel, forward) * horizon + along {
            let side = yxz(delta, right);
            let width = (v.param(0x10) + 0.5) + o.width();
            let overlap = if side > 0.0 {
                side - width
            } else {
                width + side
            };
            if (side > 0.0 && 0.0 > overlap) || (side <= 0.0 && overlap > 0.0) {
                value += overlap;
            }
        }
    }
    v.state.set_u32(
        0x54,
        if value < 0.0 {
            0
        } else if value > 10.0 {
            200
        } else {
            (value / 0.05) as u32
        },
    );
}
fn steering(
    v: &Vehicle,
    a: V3,
    b: V3,
    fraction: f32,
    horizon: f32,
    lateral: f32,
) -> Result<(f32, V3, f32)> {
    let delta = sub(b, a);
    let length = sqrt(delta[2] * delta[2] + delta[0] * delta[0]);
    ensure!(length != 0.0, "AI target has zero horizontal length");
    let scale = lateral / length;
    let offset = [delta[2] * scale, 0.0 * scale, -delta[0] * scale];
    let right = v.basis(0);
    let up = v.basis(1);
    let forward = v.basis(2);
    let angle = xyz(v.state.vec(0x70), up) * horizon;
    let predicted = super::math::scale(
        sub(
            super::math::scale(forward, cos(angle)),
            super::math::scale(right, sin(angle)),
        ),
        v.param(0xb8),
    );
    let target = add(
        super::math::scale(a, 1.0 - fraction),
        super::math::scale(b, fraction),
    );
    let error = sub(
        sub(
            add(sub(target, v.state.vec(0x58)), offset),
            super::math::scale(v.state.vec(0x64), horizon),
        ),
        predicted,
    );
    let lateral_error = yxz(error, right);
    Ok((
        if 0.0 > lateral_error { 1.0 } else { -1.0 },
        offset,
        lateral_error,
    ))
}
fn finish(
    v: &mut Vehicle,
    displacement: V3,
    mut action: i32,
    steer: f32,
    speed: f32,
) -> (i32, f32) {
    let up = v.basis(1);
    let forward = v.basis(2);
    let along = yxz(displacement, forward);
    let vel = v.state.vec(0x64);
    let forward_speed = yxz(vel, forward);
    if action != 0 {
        if 0.0 > along {
            action = -100;
        } else if 0.0 > forward_speed {
            action = 100;
        } else {
            let side = cross(vel, up);
            let dot = yxz(side, displacement);
            let target = if 1.0 > dot && dot > -1.0 {
                1000.0
            } else {
                let strength = v.state.get(0xcc) * if dot > 0.0 { 100.0 } else { -100.0 };
                let squared = yxz(displacement, displacement);
                sqrt(sqrt(yxz(side, side)) * ((squared * (strength * 0.5)) / dot))
            };
            action = if v.state.raw[2] == 2 {
                if target > speed && super::vehicle::COOLDOWN_SPEED > forward_speed {
                    100
                } else {
                    1
                }
            } else if target > speed {
                100
            } else {
                i32::from(target > forward_speed)
            };
        }
    }
    v.state.set_u32(
        0xc,
        if 3.0 > speed && !(0..=1).contains(&action) {
            v.state.u32(0xc).wrapping_add(1)
        } else {
            0
        },
    );
    (action, steer)
}
fn fuel_threshold(per_lap: u32) -> u32 {
    if per_lap == 0 {
        return 0;
    }
    per_lap.saturating_add((per_lap / 10).min(65535_u32.saturating_sub(per_lap) / 4))
}

/// World units short of the finish line within which a car's lap counter may
/// already have counted the line.
const FINISH_BAND: f32 = 5.;

/// Distance along the closed AI line in plan view from `position` to the
/// finish line, the last of `gates`, and the line's length.
fn line_to_finish(line: &[V3], gates: &[[f64; 4]], position: V3) -> Option<(f32, f32)> {
    let &[x, z, ex, ez] = gates.last()?;
    let finish = [((x + ex) * 0.5) as f32, ((z + ez) * 0.5) as f32];
    let mut length = 0f32;
    let mut best = [(f32::INFINITY, 0f32); 2];
    for (i, &a) in line.iter().enumerate() {
        let b = line[(i + 1) % line.len()];
        let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
        let segment = dx.hypot(dz);
        for (k, p) in [finish, [position[0], position[2]]].into_iter().enumerate() {
            let t = (((p[0] - a[0]) * dx + (p[1] - a[2]) * dz) / (segment * segment).max(0.0001))
                .clamp(0., 1.);
            let distance = (p[0] - a[0] - t * dx).powi(2) + (p[1] - a[2] - t * dz).powi(2);
            if distance < best[k].0 {
                best[k] = (distance, length + t * segment);
            }
        }
        length += segment;
    }
    (length > 0.).then(|| ((best[0].1 - best[1].1).rem_euclid(length), length))
}

/// Laps a car at `position` with `completed` laps on its counter still
/// drives: those after the current one plus the rest of this lap to the
/// finish line. Just short of the line the counter may already have counted
/// it, so that case and a course without gates count the whole current lap.
pub(super) fn laps_to_finish(w: &World, completed: u16, position: V3) -> f32 {
    let after = w.laps.saturating_sub(completed).saturating_sub(1);
    f32::from(after) + rest_of_lap(line_to_finish(&w.ai_racing, w.recovery.gates(), position))
}

fn rest_of_lap(to_finish: Option<(f32, f32)>) -> f32 {
    match to_finish {
        Some((ahead, length)) if ahead >= FINISH_BAND => ahead / length,
        Some((ahead, length)) => (ahead + length) / length,
        None => 1.,
    }
}

/// Fuel to stay out at pit entry: the estimate to the finish and a quarter
/// lap. AI lines run a few percent over the track's lap length, and a spin or
/// a recovery after the last chance to stop cannot be refuelled.
const STAY_OUT_RESERVE: f64 = 0.25;
/// A crew fills an AI to the finish and half a lap: fuel goes in at about
/// half a lap a second, much cheaper than running dry.
const FILL_RESERVE: f64 = 0.5;

/// Fuel a car at `position` needs to finish by the estimate, with `reserve`
/// laps more.
fn fuel_to_finish(w: &World, completed: u16, position: V3, reserve: f64) -> f64 {
    let per_lap = f64::from(u32::from(w.settings.fuel_use) * w.track_length);
    per_lap * (f64::from(laps_to_finish(w, completed, position)) + reserve)
}

/// Fuel an AI at pit entry needs to stay out to the finish.
pub(super) fn fuel_to_stay_out(w: &World, completed: u16, position: V3) -> f64 {
    fuel_to_finish(w, completed, position, STAY_OUT_RESERVE)
}

/// Fuel a crew fills a GR2 or extended-grid AI to, or a full tank.
pub(super) fn fuel_to_fill(w: &World, completed: u16, position: V3) -> f64 {
    fuel_to_finish(w, completed, position, FILL_RESERVE)
}

/// Ticks a wheel change keeps a car in the box: two crew members a side, each
/// wheel 2.5 seconds, with the walk to the car.
const WHEEL_CHANGE_TICKS: f32 = 300.;

/// Whether the crew leaves an AI on worn tyres of the compound it needs. GR2
/// AI and extended-grid AI on the authored line keep them when fresh ones
/// would not win back the time the change adds over refuelling and repairs;
/// humans and classic-grid AI on the authored line always get fresh tyres.
pub(super) fn keeps_tyres(v: &Vehicle, slot: usize, w: &World) -> bool {
    if w.skills[slot].is_none()
        || !(w.gr2_ai.is_some() || w.extended_starting_grid)
        || w.settings.tyre_wear == 0
    {
        return false;
    }
    let per_lap = u32::from(w.settings.fuel_use) * w.track_length;
    let completed = v.state.u16(0xd4);
    let position = v.state.vec(0x58);
    let need = fuel_to_fill(w, completed, position);
    // A car that cannot carry the finish fills its tank and judges that stint.
    let (target, stint) = if need > 65535. {
        (65535., 65535. / per_lap as f32)
    } else {
        (need, laps_to_finish(w, completed, position))
    };
    let refuel = ((target - f64::from(v.state.u16(0xe0))).max(0.) / 128.) as f32;
    let repair = (u32::from(v.state.u16(0xe2)).div_ceil(6600) * 51) as f32;
    super::tyres::keep_worn(v, slot, w, stint, WHEEL_CHANGE_TICKS - refuel.max(repair))
}

/// Whether an AI at pit entry stops for fuel. `remaining` counts the laps after
/// the current one and `need` is [`fuel_to_stay_out`]. The final lap never stops,
/// so a car short of the finish stops on the lap before it whatever the crews'
/// load.
pub(super) fn fuel_stop(
    fuel: u16,
    per_lap: u32,
    remaining: u16,
    need: f64,
    free_crew: bool,
) -> bool {
    if per_lap == 0 || remaining == 0 || f64::from(fuel) >= need {
        return false;
    }
    let mandatory = remaining == 1 || u32::from(fuel) < fuel_threshold(per_lap);
    // A fraction of the tank, bounded by three estimated laps and at least two
    // laps' worth of fuel spent. Short-range tanks cannot open a window all race.
    let window = (65535_u32 / 4)
        .max(per_lap.saturating_mul(3) / 2)
        .min(per_lap.saturating_mul(3))
        .min(65535_u32.saturating_sub(per_lap.saturating_mul(2)));
    mandatory || (free_crew && u32::from(fuel) <= window)
}

fn classic_pit_decision(v: &mut Vehicle, slot: usize, w: &mut World) -> Result<()> {
    if v.state.u32(0x50) as usize != w.ai_entry {
        return Ok(());
    }
    let mut commit = v.state.raw[2] == 1;
    if !commit && w.leader_lap < w.laps {
        let remaining = i32::from(w.laps) - i32::from(v.state.u16(0xd4)) - 1;
        let use_ = u32::from(w.settings.fuel_use);
        let length = w.track_length;
        let fuel = u32::from(v.state.u16(0xe0));
        let damage = u32::from(v.state.u16(0xe2));
        // The original counts whole laps after this one; the rest of this
        // lap and a reserve keep a car that stays out from running dry.
        let need = fuel_to_stay_out(w, v.state.u16(0xd4), v.state.vec(0x58));
        if remaining > 0 && need > f64::from(fuel) {
            let per_lap = use_ * length;
            ensure!(per_lap > 0, "Invalid AI fuel capacity");
            let capacity = 65536 / per_lap;
            ensure!(capacity > 0, "AI fuel capacity is zero");
            let after = remaining as f32 - 1.0;
            if (after / capacity as f32) as i32
                > ((after - (fuel / per_lap) as f32) / capacity as f32) as i32
            {
                let laps_after = remaining as f32
                    - ((remaining as f32 / capacity as f32) as i32 * capacity as i32) as f32;
                commit = (laps_after * damage as f32) * length as f32 > 20000000.0;
            } else if damage > 1000 {
                commit = true;
            } else {
                let trips = (remaining as f32 / capacity as f32 + 1.0) as i32;
                commit = (((trips as i64 * i64::from(fuel)) as f32 * w.rng.take()) as i64)
                    < i64::from(per_lap);
            }
            // The final lap never stops: this is the last chance.
            commit = commit || remaining == 1;
        } else {
            commit = (damage as f32 * remaining as f32) * length as f32 > 20000000.0;
        }
    }
    commit = commit || super::tyres::weather_check(v, slot, w);
    if commit {
        v.state.set_u32(0x50, 1);
        v.state.raw[1] = 1;
    }
    Ok(())
}
fn pit_decision(v: &mut Vehicle, slot: usize, w: &mut World) -> Result<()> {
    // Tracks without service still run with consumption and damage enabled.
    if w.ai_pit.len() < 2 || w.pits.is_empty() {
        return Ok(());
    }
    if !w.extended_starting_grid {
        return classic_pit_decision(v, slot, w);
    }
    if v.state.u32(0x50) as usize != w.ai_entry || v.state.raw[2] == 2 || w.leader_lap >= w.laps {
        return Ok(());
    }
    // Fuel covers the rest of this lap from pit entry; damage plans laps after it.
    let remaining = w.laps.saturating_sub(v.state.u16(0xd4)).saturating_sub(1);
    let free = w
        .pit_traffic
        .as_ref()
        .is_some_and(|traffic| traffic.has_free_crew());
    let fuel = fuel_stop(
        v.state.u16(0xe0),
        u32::from(w.settings.fuel_use) * w.track_length,
        remaining,
        fuel_to_stay_out(w, v.state.u16(0xd4), v.state.vec(0x58)),
        free,
    );
    let damage =
        (f32::from(v.state.u16(0xe2)) * f32::from(remaining)) * w.track_length as f32 > 20000000.;
    if fuel || damage || super::tyres::weather_check(v, slot, w) {
        v.state.set_u32(0x50, 1);
        v.state.raw[1] = 1;
    }
    Ok(())
}
fn approaching(v: &Vehicle, cars: &[impl Traffic], slot: usize, p: &PitRecord, w: &World) -> bool {
    let center = p.vec(0x16c);
    let own = sub(center, v.state.vec(0x58));
    let distance = yxz(own, own);
    let axis = p.vec(0x178);
    for (j, o) in cars.iter().enumerate() {
        if !interacts(w, slot, j) {
            continue;
        }
        let delta = sub(center, o.position());
        if distance <= yxz(delta, delta) {
            continue;
        }
        let vel = o.velocity();
        let mut projection = yxz(delta, vel);
        if projection <= 0.0 {
            continue;
        }
        projection /= yxz(vel, vel) + 225.0;
        let mut future = sub(delta, scale(vel, projection));
        let across = yxz(axis, future) * 0.5;
        future = sub(future, scale(axis, across));
        if 25.0 > yxz(future, future) {
            return true;
        }
    }
    false
}
fn pit_point(w: &World, index: i64) -> Result<V3> {
    if index >= w.ai_pit.len() as i64 {
        let index =
            (index - w.ai_pit.len() as i64 + w.ai_exit as i64).rem_euclid(w.ai_racing.len() as i64);
        point(&w.ai_racing, index)
    } else {
        point(&w.ai_pit, index)
    }
}
fn pit_pair(w: &World, index: i64) -> Result<(V3, V3)> {
    if index >= w.ai_pit.len() as i64 {
        let count = w.ai_racing.len() as i64;
        let index = (index - w.ai_pit.len() as i64 + w.ai_exit as i64).rem_euclid(count);
        // Racing is a closed loop: point zero follows the final point.
        let before = (index - 1).rem_euclid(count);
        Ok((point(&w.ai_racing, before)?, point(&w.ai_racing, index)?))
    } else {
        Ok((point(&w.ai_pit, index - 1)?, point(&w.ai_pit, index)?))
    }
}
fn pit_route(
    v: &mut Vehicle,
    cars: &[impl Traffic],
    slot: usize,
    w: &mut World,
    speed: f32,
) -> Result<(i32, f32)> {
    let state = usize::from(v.state.raw[1]);
    let mut cursor = i64::from(v.state.u32(0x50));
    if state >= 3 {
        ensure!(state - 3 < w.pits.len(), "Invalid AI crew target");
        let p = w
            .pit_traffic
            .as_ref()
            .and_then(|t| t.service(slot))
            .map_or(&w.pits[state - 3], |s| &s.record);
        if super::pits::owner(p) == Some(slot) {
            if w.extended_starting_grid {
                v.state.set_u32(0xc, 0);
            }
            let complete = [1, 2, 8].iter().all(|&i| p.raw[i] == 255);
            let fuel = v.state.u16(0xe0);
            // Extended-grid crews fill to the finish; classic ones count the
            // whole current lap, as the original does.
            let enough = if w.extended_starting_grid {
                f64::from(fuel) > fuel_to_fill(w, v.state.u16(0xd4), v.state.vec(0x58))
            } else {
                i64::from(fuel)
                    > (i64::from(w.laps) - i64::from(v.state.u16(0xd4)))
                        * i64::from(w.settings.fuel_use)
                        * i64::from(w.track_length)
            };
            if complete && (enough || p.raw[7] == 255) {
                v.state.raw[1] = 2;
                return Ok((1, 0.0));
            }
            return Ok((if w.extended_starting_grid { 0 } else { 1 }, 0.0)); // Extended service holds the brake until work is done.
        }
        let delta = sub(p.vec(0x16c), v.state.vec(0x58));
        if w.pit_traffic.is_some() && 4.0 > yxz(delta, delta) {
            // Brake at the crew while service starts; do not trigger stuck recovery.
            v.state.set_u32(0xc, 0);
            return Ok((0, 0.0));
        }
        let axis = p.vec(0x178);
        let error = sub(delta, scale(axis, yxz(delta, axis) * 0.5));
        let steer = if 0.0 > yxz(error, v.basis(0)) {
            1.0
        } else {
            -1.0
        };
        let bound = ((sqrt(yxz(error, error)) * 2.0) * v.state.get(0xcc)) * 100.0;
        let action = if speed * speed > bound || 4.0 > yxz(delta, delta) {
            0
        } else {
            1
        };
        if w.pit_traffic.is_none()
            && (approaching(v, cars, slot, p, w)
                || (super::pits::owner(p).is_some_and(|owner| owner != slot)))
        {
            v.state.raw[1] = 1;
        }
        return Ok(finish(v, error, action, steer, speed));
    }
    let a = point(&w.ai_pit, cursor - 1)?;
    let b = point(&w.ai_pit, cursor)?;
    let delta = sub(b, a);
    let distance = sub(v.state.vec(0x58), a);
    let grip = v.state.get(0xcc) * 100.0;
    let horizon = (2.5 / sqrt(grip)) * (v.state.u32(0x4c).min(100) as f32 * 0.01);
    let projection = yxz(distance, delta) / (yxz(delta, delta) + 0.0001);
    if projection > 0.0 {
        avoidance(v, cars, slot, horizon, w.rng.take() * 3.0 + 3.5, w);
        cursor += 1;
        v.state.set_u32(0x50, cursor as u32);
    }
    let ahead = (((horizon / 5.0) * speed + 1.0) + projection).max(0.0);
    let (a, b) = pit_pair(w, cursor + ahead as i64)?;
    let (steer, offset, _) = steering(
        v,
        a,
        b,
        ahead - (ahead as i64) as f32,
        horizon,
        v.state.u32(0x54) as f32 * 0.02 - 2.0,
    )?;
    let braking = cursor - ((((speed * -0.016) * speed) * horizon) * horizon) as i64 + 1;
    let displacement = sub(add(pit_point(w, braking)?, offset), v.state.vec(0x58));
    if braking < w.ai_pit.len() as i64 && state == 1 {
        let target = cursor - (((speed * -0.1) * speed) / grip) as i64 + 1;
        let (a, b) = pit_pair(w, target)?;
        let direction = sub(b, a);
        if w.extended_starting_grid {
            if let Some(crew) = w
                .pit_traffic
                .as_ref()
                .and_then(|traffic| traffic.targets[slot])
            {
                let d = sub(b, w.pits[crew].vec(0x16c));
                if d[0] * d[0] + d[2] * d[2] < 225.
                    && d[0] * direction[0] + d[2] * direction[2] > 0.
                {
                    v.state.raw[1] = (crew + 3) as u8;
                }
            }
        } else {
            for (i, p) in w.pits.iter().enumerate() {
                let d = sub(b, p.vec(0x16c));
                if 225.0 <= d[0] * d[0] + d[2] * d[2]
                    || d[0] * direction[0] + d[2] * direction[2] <= 0.0
                {
                    continue;
                }
                if super::pits::owner(p).is_some_and(|owner| owner != slot) {
                    continue;
                }
                v.state.raw[1] = (i + 3) as u8;
                if approaching(v, cars, slot, p, w) {
                    v.state.raw[1] = 1;
                }
                if v.state.raw[1] != 1 {
                    break;
                }
            }
        }
    }
    if cursor >= w.ai_pit.len() as i64 {
        v.state.set_u32(0x50, w.ai_exit as u32);
        v.state.raw[1] = 0;
    }
    Ok(finish(v, displacement, 1, steer, speed))
}

fn recover(v: &mut Vehicle, w: &World, counter: u32, speed: f32) -> Result<(i32, f32)> {
    let phase = counter % 400;
    if phase >= 200 {
        v.state.set_u32(
            0xc,
            if speed > 20.0 {
                counter - phase + 400
            } else {
                counter + 1
            },
        );
        return Ok((100, 0.0));
    }
    let cursor = i64::from(v.state.u32(0x50));
    let state = usize::from(v.state.raw[1]);
    let (a, b) = if state == 0 {
        (
            point(&w.ai_racing, cursor)?,
            point(&w.ai_racing, (cursor + 1) % w.ai_racing.len() as i64)?,
        )
    } else if state < 3 {
        (pit_point(w, cursor)?, pit_point(w, cursor + 1)?)
    } else {
        ensure!(state - 3 < w.pits.len(), "Invalid AI pit recovery");
        let axis = w.pits[state - 3].vec(0x178);
        let error = if xyz(v.basis(2), axis) > 0.0 {
            axis
        } else {
            axis.map(|x| -x)
        };
        v.state.set_u32(0xc, counter + 1);
        return Ok((
            -100,
            if 0.0 > yxz(error, v.basis(0)) {
                1.0
            } else {
                -1.0
            },
        ));
    };
    let delta = sub(b, a);
    let mut error = sub(a, v.state.vec(0x58));
    let projection = yxz(error, delta) / (yxz(delta, delta) + 0.0001);
    error = sub(error, scale(delta, projection));
    v.state.set_u32(0xc, counter + 1);
    Ok((
        -100,
        if 0.0 > yxz(error, v.basis(0)) {
            1.0
        } else {
            -1.0
        },
    ))
}
pub fn decide(
    v: &mut Vehicle,
    cars: &[impl Traffic],
    slot: usize,
    w: &mut World,
) -> Result<(i32, f32)> {
    decide_observed(v, cars, slot, w, &mut None)
}

/// The ordinary native decision plus its predicted racing-line lateral error.
/// Input adapters can use that error to release steering near the target.
/// Pit routing, waiting and recovery have no racing-line error observation.
/// Observing this value does not change the native decision or its writes.
pub fn decide_with_steering_error(
    v: &mut Vehicle,
    cars: &[impl Traffic],
    slot: usize,
    w: &mut World,
) -> Result<((i32, f32), Option<f32>)> {
    let mut error = None;
    let decision = decide_observed(v, cars, slot, w, &mut error)?;
    Ok((decision, error))
}

fn decide_observed(
    v: &mut Vehicle,
    cars: &[impl Traffic],
    slot: usize,
    w: &mut World,
    steering_error: &mut Option<f32>,
) -> Result<(i32, f32)> {
    let speed = sqrt(yxz(v.state.vec(0x64), v.state.vec(0x64)));
    let counter = v.state.u32(0xc);
    if w.tick < u64::from(counter) {
        return Ok((0, 0.0));
    }
    let state = usize::from(v.state.raw[1]);
    if state >= 3 {
        ensure!(state - 3 < w.pits.len(), "Invalid AI pit state");
        let delta = sub(w.pits[state - 3].vec(0x16c), v.state.vec(0x58));
        if super::pits::owner(&w.pits[state - 3]) == Some(slot)
            || (w.pit_traffic.is_some() && yxz(delta, delta) < 25.)
        {
            return pit_route(v, cars, slot, w, speed);
        }
    }
    if counter % 400 >= 140 {
        return recover(v, w, counter, speed);
    }
    if state != 0 {
        return pit_route(v, cars, slot, w, speed);
    }
    let mut cursor = v.state.u32(0x50) as usize;
    let previous = if cursor > 0 {
        cursor - 1
    } else {
        w.ai_racing.len() - 1
    };
    let a = point(&w.ai_racing, previous as i64)?;
    let b = point(&w.ai_racing, cursor as i64)?;
    let delta = sub(b, a);
    let distance = sub(v.state.vec(0x58), a);
    let horizon =
        (2.5 / sqrt(v.state.get(0xcc) * 100.0)) * (v.state.u32(0x4c).min(100) as f32 * 0.01);
    let projection = yxz(distance, delta) / (yxz(delta, delta) + 0.0001);
    if projection > 0.0 {
        let side = ((distance[0] * delta[2] - distance[2] * delta[0]) * 0.75)
            / sqrt(delta[2] * delta[2] + delta[0] * delta[0]);
        let side = (side + 1.5).clamp(0.0, 3.0);
        let lateral = (w.rng.take() * 3.0 + 2.0) + side;
        avoidance(v, cars, slot, horizon, lateral, w);
        cursor = (cursor + 1) % w.ai_racing.len();
        v.state.set_u32(0x50, cursor as u32);
        pit_decision(v, slot, w)?;
    }
    let ahead = (((horizon / 5.0) * speed + 1.0) + projection).max(0.0);
    let mut index = previous as i64 + ahead as i64;
    let fraction = ahead - (ahead as i64) as f32;
    if index >= w.ai_racing.len() as i64 {
        index -= w.ai_racing.len() as i64;
    }
    let next = (index + 1) % w.ai_racing.len() as i64;
    let lateral = v.state.u32(0x54) as f32 * 0.05 - 5.0;
    let (steer, offset, error) = steering(
        v,
        point(&w.ai_racing, index)?,
        point(&w.ai_racing, next)?,
        fraction,
        horizon,
        lateral,
    )?;
    *steering_error = Some(error);
    let mut brake = i64::from(v.state.u32(0x50))
        - ((((speed * -0.016) * speed) * horizon) * horizon) as i64
        + 1;
    if brake >= w.ai_racing.len() as i64 {
        brake -= w.ai_racing.len() as i64;
    }
    let displacement = sub(add(point(&w.ai_racing, brake)?, offset), v.state.vec(0x58));
    Ok(finish(v, displacement, 1, steer, speed))
}

#[cfg(test)]
mod pit_route_tests {
    use super::*;

    fn world(extended: bool) -> World {
        let mut w = crate::physics::tyres::tests::world(if extended { 7 } else { 1 });
        w.ai_racing = (0..127)
            .map(|i| {
                let angle = i as f32 * std::f32::consts::TAU / 127.;
                [100. + angle.cos() * 50., 0., 100. + angle.sin() * 50.]
            })
            .collect();
        w.ai_pit = vec![
            [130., 0., 100.],
            [135., 0., 100.],
            [140., 0., 100.],
            [145., 0., 100.],
        ]
        .into();
        w.ai_exit = 0;
        w
    }

    #[test]
    fn pit_targets_follow_the_racing_loop_forward_across_point_zero() {
        let mut w = world(false);
        assert_eq!(pit_pair(&w, 3).unwrap(), (w.ai_pit[2], w.ai_pit[3]));
        for (exit, offset, before, after) in [
            (0, 0, 126, 0),
            (0, 1, 0, 1),
            (0, 127, 126, 0),
            (0, 255, 0, 1),
            (1, 0, 0, 1),
            (126, 0, 125, 126),
            (126, 1, 126, 0),
            (126, 2, 0, 1),
        ] {
            w.ai_exit = exit;
            let index = w.ai_pit.len() as i64 + offset;
            assert_eq!(
                pit_pair(&w, index).unwrap(),
                (w.ai_racing[before], w.ai_racing[after]),
                "exit={exit}, offset={offset}"
            );
            assert_eq!(pit_point(&w, index).unwrap(), w.ai_racing[after]);
        }
    }

    #[test]
    fn pit_braking_and_rejoin_at_point_zero_work_in_both_grid_modes() {
        for extended in [false, true] {
            let mut w = world(extended);
            w.tick = 1000;
            let mut v = w.cars[0].clone();
            v.state.raw[1] = 1;
            v.state.set_u32(0xc, 0);
            v.state.set_u32(0x50, 2);
            v.state.set_u32(0x4c, 80);
            v.state.set(0xcc, 1.);
            v.state.set_vec(0x58, w.ai_pit[1]);
            v.state.set_vec(0x64, [32., 0., 0.]);
            let traffic = nearby(&w.cars);
            let traffic = &traffic[..w.cars.len()];
            // Braking still targets the pit lane, but the crew-search target
            // reaches racing point zero. This previously requested point -1.
            let (_, steering) = decide(&mut v, traffic, 0, &mut w).unwrap();
            assert!(steering.is_finite());

            // Departing service must finish the pit route at racing point zero.
            v.state.raw[1] = 2;
            v.state.set_u32(0x50, 3);
            v.state.set_vec(0x58, [142.5, 0., 100.]);
            let (_, steering) = decide(&mut v, traffic, 0, &mut w).unwrap();
            assert!(steering.is_finite());
            assert_eq!(v.state.raw[1], 0);
            assert_eq!(v.state.u32(0x50), 0);
        }
    }
}

#[cfg(test)]
mod fuel_tests {
    use super::{fuel_pit_required, fuel_stop};
    #[test]
    fn missing_pit_line_or_crews_skips_classic_and_extended_stop_decisions() {
        for (line, crews) in [(false, false), (false, true), (true, false)] {
            for extended in [false, true] {
                let mut w = crate::physics::tyres::tests::world(1);
                w.extended_starting_grid = extended;
                w.settings.fuel_use = 30;
                w.settings.damage = 30;
                w.weather.rain = crate::weather::Rain::Heavy;
                w.wetness = 1.;
                if !line {
                    w.ai_pit = Vec::new().into();
                }
                if !crews {
                    w.pits.clear();
                }
                let mut v = w.cars[0].clone();
                v.state.raw[1] = 0;
                v.state.raw[2] = 1;
                v.state.set_u32(0x50, w.ai_entry as u32);
                v.state.set_u16(0xe0, 1);
                v.state.set_u16(0xe2, 10000);
                let before = v.clone();
                super::pit_decision(&mut v, 0, &mut w).unwrap();
                assert_eq!(v, before);
            }
        }
    }

    #[test]
    fn drying_line_requests_dry_tyres_before_global_water_reaches_fifteen_percent() {
        for extended in [false, true] {
            let mut w = crate::physics::tyres::tests::world(1);
            w.extended_starting_grid = extended;
            w.tyres[0].wet = true;
            w.wetness = 0.39;
            w.tyre_strategy[0].line_deficit = 0.3;
            let mut v = w.cars[0].clone();
            v.state.raw[1] = 0;
            v.state.set_u32(0x50, w.ai_entry as u32);
            super::pit_decision(&mut v, 0, &mut w).unwrap();
            assert_eq!(v.state.raw[1], 1);
            assert_eq!(v.state.u32(0x50), 1);
            assert!(!crate::physics::tyres::service_wet(&w.cars[0], 0, &w));
        }
    }

    #[test]
    fn weather_compound_stop_weighs_remaining_laps_in_both_grid_modes() {
        for extended in [false, true] {
            let mut w = crate::physics::tyres::tests::world(1);
            w.extended_starting_grid = extended;
            w.weather.rain = crate::weather::Rain::Light;
            w.wetness = 0.22;
            w.leader_lap = 8;
            let mut v = w.cars[0].clone();
            v.state.set_u16(0xd4, 8);
            v.state.raw[1] = 0;
            v.state.set_u32(0x50, w.ai_entry as u32);
            super::pit_decision(&mut v, 0, &mut w).unwrap();
            assert_eq!(v.state.raw[1], 0, "Stay out on dries in a damp late race");
            w.wetness = 0.6;
            super::pit_decision(&mut v, 0, &mut w).unwrap();
            assert_eq!(v.state.raw[1], 0, "Weather is checked once per lap");
            // The next lap's first approach tick checks again.
            w.tyre_strategy[0].checked = u16::MAX;
            super::pit_decision(&mut v, 0, &mut w).unwrap();
            assert_eq!(v.state.raw[1], 1);
            assert_eq!(v.state.u32(0x50), 1);
        }
    }

    #[test]
    fn mandatory_fuel_stop_has_a_strict_safety_threshold_and_disabled_setting() {
        assert!(fuel_pit_required(10999, 20, 500, true));
        assert!(!fuel_pit_required(11000, 20, 500, true));
        assert!(!fuel_pit_required(11001, 20, 500, true));
        assert!(!fuel_pit_required(0, 0, 500, true));
        assert!(!fuel_pit_required(0, 20, 0, true));
        assert!(fuel_pit_required(17999, 20, 500, false));
        assert!(!fuel_pit_required(18000, 20, 500, false));
    }

    /// Whole laps after the current one, as the window tests were written.
    fn whole(fuel: u16, per_lap: u32, remaining: u16, free: bool) -> bool {
        fuel_stop(
            fuel,
            per_lap,
            remaining,
            f64::from(per_lap) * f64::from(remaining),
            free,
        )
    }

    #[test]
    fn fuel_window_defers_busy_crews_but_mandatory_stops_do_not() {
        assert!(whole(15000, 5000, 10, true));
        assert!(!whole(15000, 5000, 10, false));
        assert!(whole(5000, 5000, 10, false));
        assert!(!whole(15000, 5000, 2, true));
        assert!(!whole(0, 0, 10, true));
        assert!(!whole(0, 5000, 0, true));
        assert!(whole(4000, 5000, 1, false));
    }

    #[test]
    fn fuel_stop_needs_the_rest_of_the_lap_and_a_reserve_to_stay_out() {
        // Mondega at fuel use 60: pit entry is about 17% of a lap before the
        // line. The leaders stayed out there with 24k and ran dry at the flag.
        let per_lap = 60 * 385;
        let need = |laps: f64| f64::from(per_lap) * (laps + super::STAY_OUT_RESERVE);
        assert!(fuel_stop(24246, per_lap, 1, need(1.17), false));
        assert!(!fuel_stop(32900, per_lap, 1, need(1.17), false));
        // Above the safety threshold, but the next pass is the final lap.
        assert!(fuel_stop(26000, per_lap, 1, need(1.17), false));
        assert!(!fuel_stop(26000, per_lap, 2, need(2.17), false));
        assert!(
            !fuel_stop(1000, per_lap, 0, need(0.17), false),
            "Never on the final lap"
        );
    }

    #[test]
    fn distance_to_finish_runs_along_the_ai_line_to_the_last_gate() {
        let line = [
            [0., 0., 0.],
            [100., 5., 0.],
            [100., 0., 100.],
            [0., 0., 100.],
        ];
        // The finish line crosses the last side, halfway back to the first node.
        let gates = [[40., 40., 60., 40.], [-10., 50., 10., 50.]];
        let to = |p| super::line_to_finish(&line, &gates, p);
        assert_eq!(to([0., 9., 0.]), Some((350., 400.)));
        assert_eq!(to([103., 0., 50.]), Some((200., 400.)));
        assert_eq!(to([2., 0., 52.]), Some((2., 400.)));
        assert_eq!(super::line_to_finish(&line, &[], [0.; 3]), None);
        assert_eq!(super::rest_of_lap(to([103., 0., 50.])), 0.5);
        // Just short of the line the counter may already have counted it.
        assert_eq!(super::rest_of_lap(to([2., 0., 52.])), 1.005);
        assert_eq!(super::rest_of_lap(None), 1.);
    }

    #[test]
    fn short_range_tanks_do_not_open_an_optional_window_every_lap() {
        for per_lap in [1000, 10000, 20000, 30000, 60000] {
            assert!(!whole(65535, per_lap, 100, true));
        }
        assert!(!whole(35535, 30000, 10, true));
        assert!(whole(5535, 30000, 10, false));
        assert!(!whole(55535, 10000, 10, true));
        assert!(whole(16383, 10000, 10, true));
        assert!(!whole(16383, 10000, 10, false));
    }

    #[test]
    fn extended_grid_ai_keeps_worn_tyres_that_would_not_repay_a_wheel_change() {
        let mut w = crate::physics::tyres::tests::world(1);
        w.extended_starting_grid = true;
        w.skills[0] = Some(100);
        w.settings.fuel_use = 30;
        w.settings.tyre_wear = 30;
        w.tyre_strategy[0].wear_rate = 4e-5;
        w.laps = 3;
        let mut v = w.cars[0].clone();
        v.state.set_u16(0xd4, 2);
        v.state.set_u16(0xde, 57000);
        v.state.set_u16(0xe0, 65535);
        assert!(
            super::keeps_tyres(&v, 0, &w),
            "Nearly fresh tyres, last lap"
        );
        w.laps = 60;
        v.state.set_u16(0xde, 30000);
        assert!(!super::keeps_tyres(&v, 0, &w), "Worn tyres, long race");
        v.state
            .set_u16(0xde, crate::physics::tyres::AI_TYRE_STOP - 1);
        w.laps = 3;
        assert!(!super::keeps_tyres(&v, 0, &w), "Tyres the AI stops for");
        v.state.set_u16(0xde, 57000);
        // Filling an empty tank or repairing heavy damage outlasts the change.
        w.laps = 60;
        v.state.set_u16(0xe0, 0);
        assert!(!super::keeps_tyres(&v, 0, &w), "Full tank");
        w.laps = 3;
        v.state.set_u16(0xe0, 65535);
        v.state.set_u16(0xe2, 60000);
        assert!(!super::keeps_tyres(&v, 0, &w), "Repairs");
        v.state.set_u16(0xe2, 0);
        w.extended_starting_grid = false;
        assert!(
            !super::keeps_tyres(&v, 0, &w),
            "Classic grid on the authored line"
        );
        w.extended_starting_grid = true;
        w.skills[0] = None;
        assert!(!super::keeps_tyres(&v, 0, &w), "Humans");
    }
}
