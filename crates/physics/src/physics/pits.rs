//! Active service, with independent per-car crews in extended-grid sessions.
use super::{
    math::*,
    records::{PitRecord, Vehicle},
    vehicle::allocate,
    world::World,
};
use crate::physics::controls::Drive;
use anyhow::{Result, ensure};
const POSITION: usize = 0x4c;
const VELOCITY: usize = 0xac;
const TARGET: usize = 0x10c;
// Preserve the original 0..5 owners and 6..100 idle/cooldown values.
// Additional drivers use the unused high half of the owner byte.
pub fn owner(p: &PitRecord) -> Option<usize> {
    match p.raw[0] {
        0..=5 => Some(usize::from(p.raw[0])),
        128..=255 => Some(usize::from(p.raw[0] - 128) + 6),
        _ => None,
    }
}
/// A crew is servicing the car.
pub fn servicing(w: &World, slot: usize) -> bool {
    w.pit_traffic.as_ref().map_or_else(
        || w.pits.iter().any(|p| owner(p) == Some(slot)),
        |t| t.service(slot).is_some(),
    )
}
pub fn assign(p: &mut PitRecord, slot: usize) {
    p.raw[0] = if slot < 6 {
        slot as u8
    } else {
        (slot - 6 + 128) as u8
    };
}
fn departure(v: &Vehicle, m: usize) -> V3 {
    let r = v.basis(0);
    let a = v.basis(2);
    let c = v.state.vec(0x58);
    match m {
        0 => add(sub(c, scale(r, 3.0)), scale(a, 3.0)),
        1 => sub(add(scale(r, 3.0), c), scale(a, 3.0)),
        2 => add(add(scale(r, 3.0), c), scale(a, 1.5)),
        3 => add(sub(c, scale(r, 3.0)), scale(a, 1.5)),
        4 => sub(add(scale(r, 3.0), c), scale(a, 1.5)),
        5 => sub(sub(c, scale(r, 3.0)), scale(a, 1.5)),
        6 => sub(c, scale(r, 3.0)),
        _ => add(c, scale(r, 3.0)),
    }
}
/// Preserve service wheel sampling in the simulation, independent of rendering.
/// The original renderer selects the last crew owning a car, then
/// moves its stored wheel points through the tyre-change cycle.
pub fn update_wheel_points(cars: &mut [Vehicle], w: &World) {
    for (slot, car) in cars.iter_mut().enumerate() {
        let crew = if let Some(traffic) = &w.pit_traffic {
            traffic.services[slot].as_ref().map(|s| &s.record)
        } else {
            w.pits.iter().rev().find(|p| owner(p) == Some(slot))
        };
        let Some(crew) = crew else { continue };
        service_wheel_points(car, crew, &w.heightmap);
    }
}

fn service_wheel_points(v: &mut Vehicle, crew: &PitRecord, heightmap: &super::terrain::Heightmap) {
    for i in 0..4 {
        let counter = crew.raw[3 + i];
        let mut point = v.point(i);
        let mechanic = crew.vec(POSITION + (i + 2) * 12);
        if (101..=200).contains(&counter) {
            point = mechanic;
        } else if (51..=100).contains(&counter) || (201..=250).contains(&counter) {
            let fraction = f32::from(if counter <= 100 {
                counter - 50
            } else {
                250 - counter
            }) * 0.02;
            point = add(point, scale(sub(mechanic, point), fraction));
        }
        // Height is resampled even outside the interpolation phases.
        point[1] = heightmap.height(point, true);
        v.set_point(i, point);
    }
}

pub(super) fn reset(p: &mut PitRecord) {
    let c = p.vec(0x16c);
    let a = p.vec(0x178);
    let side = scale([a[2], 0.0, -a[0]], 3.0);
    p.raw[0] = 6;
    let targets = [
        add(scale(a, 2.0), c),
        add(sub(c, scale(a, 3.0)), side),
        add(add(c, scale(a, 1.5)), side),
        sub(add(c, scale(a, 1.5)), side),
        add(sub(c, scale(a, 1.5)), side),
        sub(sub(c, scale(a, 1.5)), side),
        sub(c, side),
        add(c, side),
    ];
    for (i, t) in targets.into_iter().enumerate() {
        p.set_vec(TARGET + i * 12, t);
    }
    for (i, f) in [-a[0], -a[2], -a[2], a[2], -a[2], a[2], a[2], -a[2]]
        .into_iter()
        .enumerate()
    {
        p.set(12 + i * 4, f);
    }
    for (i, f) in [-a[2], a[0], a[0], -a[0], a[0], -a[0], -a[0], a[0]]
        .into_iter()
        .enumerate()
    {
        p.set(44 + i * 4, f);
    }
}
fn service_target(p: &mut PitRecord, v: &Vehicle, m: usize) -> V3 {
    let r = v.basis(0);
    let a = v.basis(2);
    let pos = v.state.vec(0x58);
    let position = p.vec(POSITION + m * 12);
    let (target, face) = if m < 2 {
        (
            if m == 0 {
                add(pos, scale(a, v.param(0x18)))
            } else {
                sub(pos, scale(a, v.param(0x18)))
            },
            sub(pos, position),
        )
    } else if m < 6 {
        let wheel = v.wheel(m - 2);
        let center = add(add(pos, scale(r, wheel[0])), scale(a, wheel[2]));
        (
            if m == 2 || m == 4 {
                add(center, scale(r, 0.5))
            } else {
                sub(center, scale(r, 0.5))
            },
            sub(center, position),
        )
    } else {
        (
            if m == 6 {
                sub(pos, scale(r, v.param(0x10)))
            } else {
                add(pos, scale(r, v.param(0x10)))
            },
            sub(pos, position),
        )
    };
    p.set_vec(TARGET + m * 12, target);
    face
}
pub fn work(p: &mut PitRecord, v: &mut Vehicle, m: usize, w: &mut World) {
    // A car that retires during service stays retired.
    if w.settings.retires(v.state.u16(0xe0), v.state.u16(0xe2)) {
        return;
    }
    let counter = p.raw[m + 1];
    if m < 2 {
        let pos = v.state.vec(0x58);
        let relative = sub(p.vec(POSITION + m * 12), pos);
        let up = v.basis(1);
        let point = add(sub(pos, scale(up, yxz(up, relative))), relative);
        let depth = ((w.heightmap.height(point, true) + v.param(0x14)) + 0.5) - point[1];
        if depth > 0.0 {
            let mut vel = v.state.vec(0x64);
            vel[1] += depth * 0.5;
            v.state.set_vec(0x64, scale(vel, 0.9));
            let factor = depth * 0.2;
            let torque = [
                (point[2] - pos[2]) * factor,
                0.0,
                (pos[0] - point[0]) * factor,
            ];
            v.state.set_vec(
                0x70,
                add(v.state.vec(0x70), torque.map(|t| v.state.get(0xc4) * t)),
            );
        }
        p.raw[m + 1] = if p.raw[3 + 2 * m..5 + 2 * m].iter().all(|&x| x == 255) {
            255
        } else {
            1
        };
    } else if m < 6 {
        if counter > 250 {
            p.raw[m + 1] = 255;
            let remaining = p.raw[3..7].iter().filter(|&&x| x < 255).count() as u16;
            let old = v.state.u16(0xde);
            v.state.set_u16(0xde, old + (65535 - old) / (remaining + 1));
            if remaining == 0 {
                let tyres = &mut w.tyres[owner(p).expect("working crew owner")];
                tyres.wet = tyres.service_wet;
            }
        } else if p.raw[if m < 4 { 1 } else { 2 }] == 1 {
            p.raw[m + 1] = counter + 1;
        }
    } else if m == 6 {
        let fuel = v.state.u16(0xe0);
        if fuel < 65407 {
            v.state.set_u16(0xe0, fuel + 128);
        } else {
            v.state.set_u16(0xe0, 65535);
            p.raw[7] = 255;
        }
    } else {
        if counter < 50 {
            p.raw[8] = counter + 1;
        } else {
            let facing = [p.get(12 + m * 4), 0.0, p.get(44 + m * 4)];
            allocate(w, 2, 20, add(p.vec(POSITION + m * 12), facing), [0.0; 3]);
            let damage = (i32::from(v.state.u16(0xe2)) - 1) / 6600 * 6600;
            v.state.set_u16(0xe2, damage as u16);
            p.raw[8] = 0;
        }
        if v.state.u16(0xe2) == 0 {
            p.raw[8] = 255;
        }
    }
}
fn release(p: &mut PitRecord, v: &mut Vehicle, w: &mut World) {
    if let Some(slot) = owner(p) {
        w.tyres[slot].hold = 0;
        w.tyres[slot].confirm = 0;
    }
    p.raw[0] = 100;
    for m in 0..8 {
        p.set_vec(TARGET + m * 12, departure(v, m));
    }
    p.raw[1..9].fill(0);
    if i32::from(w.laps) - i32::from(v.state.u16(0xd4)) > 1
        && w.leader_lap < w.laps
        && super::ai::fuel_pit_required(
            v.state.u16(0xe0),
            w.settings.fuel_use,
            w.track_length,
            w.extended_starting_grid,
        )
    {
        v.state.raw[2] = 1;
    }
}
/// Every car keeps the original eight-worker service mechanics. The authored
/// crew mirrors one service, preferring a human, without controlling throughput.
pub fn update(cars: &mut [Vehicle], w: &mut World, keys: &[impl Copy + Into<Drive>]) -> Result<()> {
    for (slot, input) in keys.iter().enumerate().take(cars.len()) {
        let human_service = servicing(w, slot) && w.skills[slot].is_none();
        let tyres = &mut w.tyres[slot];
        if human_service {
            let drive: Drive = (*input).into();
            tyres.choose(drive.0[2] >= 50, drive.0[3] >= 50);
            tyres.confirm = (tyres.confirm + 1).min(100);
        } else {
            tyres.hold = 0;
            tyres.confirm = 0;
        }
    }
    super::pit_traffic::refresh_cars(cars, w);
    if w.pit_traffic.is_none() {
        for index in 0..w.pits.len() {
            let mut p = w.pits[index].clone();
            update_crew(&mut p, index, cars, w, None)?;
            w.pits[index] = p;
        }
        return Ok(());
    }
    let mut services = std::mem::take(&mut w.pit_traffic.as_mut().unwrap().services);
    for index in 0..w.pits.len() {
        for slot in 0..cars.len() {
            if services[slot].is_none()
                && w.pit_traffic.as_ref().unwrap().targets[slot] == Some(index)
                && !w.waiting(slot)
                && !w
                    .settings
                    .retires(cars[slot].state.u16(0xe0), cars[slot].state.u16(0xe2))
            {
                let delta = sub(cars[slot].state.vec(0x58), w.pits[index].vec(0x16c));
                if xyz(delta, delta) < 25. && cars[slot].state.get(0xa0).abs() < 3. {
                    let mut p = w.pits[index].clone();
                    reset(&mut p);
                    p.raw[1..9].fill(0);
                    for m in 0..8 {
                        p.set_vec(POSITION + m * 12, p.vec(TARGET + m * 12));
                        p.set_vec(VELOCITY + m * 12, [0.; 3]);
                    }
                    services[slot] = Some(super::pit_traffic::Service {
                        crew: index,
                        record: p,
                    });
                }
            }
            if let Some(service) = &mut services[slot]
                && service.crew == index
            {
                update_crew(&mut service.record, index, cars, w, Some(slot))?;
                if owner(&service.record).is_none() {
                    services[slot] = None;
                }
            }
        }
        let traffic = w.pit_traffic.as_ref().unwrap();
        let visible = services
            .iter()
            .enumerate()
            .filter(|(_, s)| s.as_ref().is_some_and(|s| s.crew == index))
            .min_by_key(|(slot, _)| {
                (
                    w.skills[*slot].is_some(),
                    owner(&w.pits[index]) != Some(*slot),
                    traffic.allocated_at[*slot],
                    *slot,
                )
            });
        if let Some((_, Some(service))) = visible {
            w.pits[index] = service.record.clone();
        } else {
            let mut p = w.pits[index].clone();
            if let Some(slot) = owner(&p) {
                release(&mut p, &mut cars[slot], w);
            }
            update_crew(&mut p, index, cars, w, Some(usize::MAX))?;
            w.pits[index] = p;
        }
    }
    w.pit_traffic.as_mut().unwrap().services = services;
    super::pit_traffic::refresh_cars(cars, w);
    Ok(())
}

/// Removing a stage finisher or a retired car also releases its owned crews
/// and reservations.
pub(super) fn remove_finished(cars: &mut [Vehicle], w: &mut World) {
    for (slot, car) in cars.iter_mut().enumerate() {
        if !w.removed(slot) {
            continue;
        }
        if let Some(traffic) = &mut w.pit_traffic {
            traffic.remove(slot);
        }
        for index in 0..w.pits.len() {
            if owner(&w.pits[index]) == Some(slot) {
                let mut crew = w.pits[index].clone();
                release(&mut crew, car, w);
                w.pits[index] = crew;
            }
        }
        if w.skills[slot].is_some() {
            car.state.raw[1] = 0;
        }
    }
}

#[cfg(test)]
mod rally_tests {
    use super::*;
    #[test]
    fn a_removed_retired_car_releases_its_crew() {
        let mut world = crate::physics::tyres::tests::world(1);
        world.settings.fuel_use = 20;
        world.settings.terminal_damage = true;
        world.cars[0].state.set_u16(0xe0, 0);
        world.observe_retirements();
        assert_eq!(world.retired_at[0], Some(world.tick));
        assign(&mut world.pits[0], 0);
        for (ticks, removed) in [(299, false), (300, true)] {
            world.tick = world.retired_at[0].unwrap() + ticks;
            assert_eq!(world.removed(0), removed);
            let mut cars = std::mem::take(&mut world.cars);
            remove_finished(&mut cars, &mut world);
            world.cars = cars;
            assert_eq!(owner(&world.pits[0]).is_none(), removed);
        }
    }
    #[test]
    fn rally_removal_releases_service_and_visible_crew() {
        let mut world = crate::physics::tyres::tests::world(1);
        let mut grid = super::super::start_grid::StartGrid::new(&[0], 1, 3.0.try_into().unwrap());
        grid.rally = true;
        grid.finished_at[0] = Some(0);
        world.start_grid = Some(grid);
        world.tick = 300;
        assign(&mut world.pits[0], 0);
        let mut traffic =
            super::super::pit_traffic::PitTraffic::for_track(1, &world.pits, &world.ai_pit);
        traffic.targets[0] = Some(0);
        traffic.allocated_at[0] = Some(0);
        traffic.services[0] = Some(super::super::pit_traffic::Service {
            crew: 0,
            record: world.pits[0].clone(),
        });
        world.pit_traffic = Some(traffic);
        let mut cars = std::mem::take(&mut world.cars);
        remove_finished(&mut cars, &mut world);
        world.cars = cars;
        super::super::pit_traffic::refresh(&mut world);
        let traffic = world.pit_traffic.as_ref().unwrap();
        assert!(traffic.targets[0].is_none() && traffic.services[0].is_none());
        assert!(owner(&world.pits[0]).is_none());
        traffic.validate_cars(&world.cars, &world.pits).unwrap();
    }
}

fn update_crew(
    p: &mut PitRecord,
    index: usize,
    cars: &mut [Vehicle],
    w: &mut World,
    only_slot: Option<usize>,
) -> Result<()> {
    let mut flags = [false; 8];
    for (slot, v) in cars.iter_mut().enumerate() {
        if w.waiting(slot) || only_slot.is_some_and(|s| s != slot) {
            continue;
        }
        let relative = sub(v.state.vec(0x58), p.vec(0x16c));
        let distance = xyz(relative, relative);
        if distance < 100.0 {
            if distance < 25.0 && -3.0 < v.state.get(0xa0) && v.state.get(0xa0) < 3.0 {
                if owner(p).is_none()
                    && !w.settings.retires(v.state.u16(0xe0), v.state.u16(0xe2))
                    && w.pit_traffic
                        .as_ref()
                        .is_none_or(|t| t.can_claim(slot, index))
                {
                    assign(p, slot);
                    w.tyres[slot].hold = 0;
                    w.tyres[slot].confirm = 0;
                    w.tyres[slot].service_wet = super::tyres::service_wet(v, slot, w);
                    if w.tyres[slot].wet == w.tyres[slot].service_wet
                        && (v.state.u16(0xde) > 65000 || super::ai::keeps_tyres(v, slot, w))
                    {
                        p.raw[3..7].fill(255);
                    }
                    if v.state.raw[2] < 2 {
                        v.state.raw[2] = 0;
                    }
                }
            } else if owner(p) == Some(slot) {
                release(p, v, w);
            }
            // Ghost cars must not disturb workers belonging to another service.
            if owner(p) != Some(slot) && w.pit_traffic.as_ref().is_some_and(|t| t.ghost[slot]) {
                continue;
            }
            for (m, flag) in flags.iter_mut().enumerate() {
                let mut position = p.vec(POSITION + m * 12);
                let mut velocity = p.vec(VELOCITY + m * 12);
                let relative = sub(position, v.state.vec(0x58));
                let squared = yxz(relative, relative);
                if v.param(0x18) * v.param(0x18) <= squared {
                    continue;
                }
                let local = [
                    yxz(v.basis(0), relative) / v.param(0x10),
                    yxz(v.basis(1), relative) / v.param(0x14),
                    xyz(v.basis(2), relative) / v.param(0x18),
                ];
                if yxz(local, local) >= 1.0 {
                    continue;
                }
                let impulse = sub(
                    add(
                        scale(sub(v.state.vec(0x64), velocity), 0.1),
                        scale(divide(relative, squared + 0.1), 3.0),
                    ),
                    scale(w.acceleration, 0.05),
                );
                position = sub(position, scale(w.acceleration, 0.0005));
                velocity = add(velocity, impulse);
                let speed = sqrt(xyz(v.state.vec(0x64), v.state.vec(0x64)));
                if f32::from(v.state.raw[8]) * speed > 100.0 {
                    allocate(w, 8, (speed * 5.0) as i64 as u8, position, velocity);
                    v.state.raw[8] = 0;
                } else {
                    v.state.raw[8] = v.state.raw[8].wrapping_add(1);
                }
                let factor = (1.0 - (400.0 / v.state.get(0xc8)) / (speed + 2.0)).max(0.0);
                v.state.set_vec(0x64, scale(v.state.vec(0x64), factor));
                if owner(p) == Some(slot) {
                    *flag = true;
                }
                p.set_vec(POSITION + m * 12, position);
                p.set_vec(VELOCITY + m * 12, velocity);
            }
        } else if owner(p) == Some(slot) {
            release(p, v, w);
        }
    }
    if p.raw[0] == 7 {
        reset(p);
    } else if (7..128).contains(&p.raw[0]) {
        p.raw[0] -= 1;
    }
    let owner = owner(p).unwrap_or(usize::MAX);
    ensure!(
        owner == usize::MAX || owner < cars.len(),
        "Pit owner absent from roster"
    );
    if owner < cars.len()
        && w.tyres[owner].hold.abs() == 100
        && p.raw[3..7].iter().all(|&counter| counter == 255)
        && w.tyres[owner].wet != w.tyres[owner].service_wet
    {
        // A late request still needs a full wheel change, including lifting.
        p.raw[1..7].fill(0);
    }
    if owner < cars.len() && cars[owner].state.u16(0xe2) > 0 && p.raw[8] == 255 {
        p.raw[8] = 0;
    }
    for (m, flag) in flags.iter_mut().enumerate() {
        let mut position = p.vec(POSITION + m * 12);
        let mut velocity = p.vec(VELOCITY + m * 12);
        let mut foot = position;
        foot[1] -= 0.7;
        let (ground, normal) = w.heightmap.query(foot)?;
        let mut correction = sub(ground, position);
        correction[1] += 0.7;
        if yxz(normal, correction) > 0.0001 {
            *flag = true;
            velocity = sub(velocity, scale(normal, yxz(velocity, normal)));
        }
        if *flag {
            position = add(position, correction);
            p.set_vec(POSITION + m * 12, position);
            let mut face = [0.0; 3];
            if p.raw[m + 1] == 255 {
                ensure!(owner < cars.len(), "Completed crew member without owner");
                p.set_vec(TARGET + m * 12, departure(&cars[owner], m));
            } else if owner < cars.len() {
                face = service_target(p, &cars[owner], m);
            }
            let squared = face[2] * face[2] + face[0] * face[0];
            if squared > 0.0001 {
                face = divide(face, sqrt(squared));
                p.set(12 + m * 4, face[0]);
                p.set(44 + m * 4, face[2]);
            }
            let target = p.vec(TARGET + m * 12);
            let dx = target[0] - position[0];
            let dz = target[2] - position[2];
            let distance = dz * dz + dx * dx;
            if distance > 0.1 {
                let scale = 10.0 / sqrt(distance);
                velocity[0] += scale * dx;
                velocity[1] += scale * 0.0;
                velocity[2] += scale * dz;
            }
            velocity = scale(velocity, 0.5);
        }
        if owner < cars.len() && p.raw[m + 1] < 255 {
            let target = p.vec(TARGET + m * 12);
            let dx = target[0] - position[0];
            let dz = target[2] - position[2];
            if 0.1 > dz * dz + dx * dx {
                work(p, &mut cars[owner], m, w);
            } else if m < 2 {
                p.raw[m + 1] = 0;
            }
        }
        velocity = scale(velocity, 0.98);
        position = add(position, divide(velocity, 100.0));
        velocity = add(velocity, divide(w.acceleration, 100.0));
        p.set_vec(POSITION + m * 12, position);
        p.set_vec(VELOCITY + m * 12, velocity);
    }

    Ok(())
}

#[cfg(test)]
mod wheel_point_tests {
    use super::*;
    use crate::physics::{records::Definition, terrain::Heightmap};
    use serde_json::Value;

    #[test]
    fn manual_pit_choice_is_disabled_for_ai_and_driving() {
        for (water, ai, at_crew) in [(0., true, true), (0.2, true, true), (0.2, false, false)] {
            let mut w = super::super::tyres::tests::world(1);
            w.wetness = water;
            if ai {
                w.skills[0] = Some(100);
            }
            w.cars[0].state.set_vec(
                0x58,
                if at_crew {
                    w.pits[0].vec(0x16c)
                } else {
                    [0.; 3]
                },
            );
            w.cars[0].state.set(0xa0, 0.);
            let mut cars = w.cars.clone();
            for _ in 0..101 {
                update(&mut cars, &mut w, &[[false, false, false, true]]).unwrap();
            }
            assert_eq!(w.tyres[0].hold, 0);
            assert!(!w.tyres[0].service_wet);
        }
    }

    #[test]
    fn pit_changes_compound_only_after_all_wheels_and_latches_weather_at_admission() {
        let mut w = super::super::tyres::tests::world(1);
        w.pits.truncate(1);
        w.weather.rain = crate::weather::Rain::Heavy;
        let mut cars = w.cars.clone();
        cars[0].state.set_vec(0x58, w.pits[0].vec(0x16c));
        cars[0].state.set(0xa0, 0.);
        cars[0].state.set_vec(0x64, [0.; 3]);
        cars[0].state.set_u16(0xde, 65535);
        update(&mut cars, &mut w, &[[false; 4]]).unwrap();
        assert_eq!(owner(&w.pits[0]), Some(0));
        assert!(w.pits[0].raw[3..7].iter().all(|&c| c != 255));
        assert!(!w.tyres[0].wet && w.tyres[0].service_wet);
        let mut p = w.pits[0].clone();
        release(&mut p, &mut cars[0], &mut w);
        assert!(
            !w.tyres[0].wet,
            "Leaving before service cannot change compound"
        );
        w.weather.rain = crate::weather::Rain::None;
        let mut p = w.pits[0].clone();
        p.raw[3..7].fill(251);
        for m in 2..6 {
            work(&mut p, &mut cars[0], m, &mut w);
            assert_eq!(w.tyres[0].wet, m == 5);
        }
        assert_eq!(cars[0].state.u16(0xde), 65535);
        // A dry stop must also replace fresh wets, rather than skipping wheels.
        w.wetness = 0.1;
        w.pits[0].raw[0] = 6;
        update(&mut cars, &mut w, &[[false; 4]]).unwrap();
        assert!(!w.tyres[0].service_wet);
        assert!(w.pits[0].raw[3..7].iter().all(|&c| c != 255));
        let mut p = w.pits[0].clone();
        p.raw[3..7].fill(251);
        for m in 2..6 {
            work(&mut p, &mut cars[0], m, &mut w);
        }
        assert!(!w.tyres[0].wet);
    }

    #[test]
    fn service_wheel_points_follow_the_ground_for_each_body_size() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/native-pit-wheel-points-v1.json"
        ))
        .unwrap();
        let heights =
            crate::reference::unhex(fixture["height_samples_hex"].as_str().unwrap()).unwrap();
        for (index, case) in fixture["cases"].as_array().unwrap().iter().enumerate() {
            let vector = |key: &str| {
                std::array::from_fn(|i| f32::from_bits(case[key][i].as_u64().unwrap() as u32))
            };
            let map = Heightmap::new(&heights, case["size"].as_f64().unwrap() as f32).unwrap();
            for body_points in [0, 6, 10] {
                let mut definition = Definition::default();
                definition.raw[0xbd] = body_points;
                let mut car = Vehicle {
                    state: Default::default(),
                    definition,
                };
                let mut crew = PitRecord::default();
                for i in 0..4 {
                    car.set_point(i, vector("point"));
                    crew.raw[3 + i] = case["counter"].as_u64().unwrap() as u8;
                    crew.set_vec(POSITION + (i + 2) * 12, vector("mechanic"));
                }
                let before = car.state.raw;
                service_wheel_points(&mut car, &crew, &map);
                for i in 0..4 {
                    assert_eq!(
                        car.point(i).map(f32::to_bits),
                        vector("expected").map(f32::to_bits),
                        "case {index}, wheel {i}"
                    );
                }
                let offset = car.point_offset();
                assert_eq!(car.state.raw[..offset], before[..offset]);
                assert_eq!(car.state.raw[offset + 48..], before[offset + 48..]);
            }
        }
    }
}
