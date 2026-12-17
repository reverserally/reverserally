//! Tyre marks and loose-material transport, including simulation-owned redraw RNG.
use super::{math::*, records::Vehicle, vehicle::allocate, world::World};
use anyhow::{Result, ensure};
fn rows(cx: f32, cz: f32, radius: f32, width: usize, height: usize) -> Vec<(usize, usize)> {
    let mut cells = Vec::new();
    let rr = radius * radius;
    for row in ((cz - radius + 1.0) as i32).max(0)..((radius + cz + 1.0) as i32).min(height as i32)
    {
        let dz = row as f32 - cz;
        let squared = rr - dz * dz;
        if squared < 0.0 {
            continue;
        }
        let half = sqrt(squared);
        for col in ((cx - half + 1.0) as i32).max(0)..(((cx + 1.0) + half) as i32).min(width as i32)
        {
            cells.push((col as usize, row as usize));
        }
    }
    cells
}
pub fn draw(w: &mut World, x: usize, z: usize) -> Result<()> {
    let material = usize::from(w.material[z * w.surface_side() + x]);
    let d = &mut w.drawing;
    let (point, normal) = w.heightmap.query([
        (x as f32 + 0.5) * d.cell,
        d.height,
        (z as f32 + 0.5) * d.cell,
    ])?;
    let delta = sub(point, d.camera);
    let distance = yxz(delta, d.depth_axis);
    if distance <= 0.0001 {
        return Ok(());
    }
    let sx = (yxz(delta, d.horizontal) / distance + 0.5) * d.scale;
    let sy = (yxz(delta, d.vertical) / distance + d.aspect * 0.5) * d.scale;
    let ny = delta[1] - distance;
    let magnitude = sqrt((ny * ny + delta[0] * delta[0]) + delta[2] * delta[2]);
    let numerator = (normal[1] * ny + normal[0] * delta[0]) + normal[2] * delta[2];
    let cosine = (numerator / (magnitude + 0.001)).min(0.0);
    let illumination = sqrt(1.0 - cosine * cosine);
    let radius = (((d.size * 0.71)
        * (1.0 / crate::terrain_data::surface_side(w.material.len()) as f32))
        * d.scale)
        / distance;
    let depth = ((distance - 0.1) / d.depth_scale) as i32;
    for (col, row) in rows(sx, sy, radius, d.width, d.rows) {
        let i = row * d.width + col;
        if depth > i32::from(d.depth[i]) || d.pixels[i] >= 120 {
            continue;
        }
        let light = i32::from(d.light[material]);
        let dark = i32::from(d.dark[material]);
        if d.pixels[i] == d.base[i] {
            let value = if material < 40 {
                light
            } else {
                (w.rng.take() * 3.0 + light as f32 - 1.0) as i32
            };
            d.base[i] = value as u8;
            d.pixels[i] = value as u8;
        } else {
            let sample = w.rng.take();
            let shade = (light - dark) as f32 * illumination + dark as f32;
            if material < 40 {
                d.pixels[i] = (shade + sample) as i32 as u8;
                d.base[i] = light as u8;
            } else {
                let noise = sample * 3.0;
                d.pixels[i] = (shade + noise - 1.0) as i32 as u8;
                d.base[i] = (light as f32 + noise - 1.0) as i32 as u8;
            }
        }
    }
    Ok(())
}
fn loose(w: &mut World, x: usize, z: usize, load: f32, v: &Vehicle) -> Result<()> {
    if load <= 0.001 {
        return Ok(());
    }
    let velocity = v.state.vec(0x64);
    let forward = v.basis(2);
    let drive = v.state.get(0xa0);
    let dx = velocity[0] - drive * forward[0];
    let dz = velocity[2] - drive * forward[2];
    let tx = (x as i32 + (dx * w.rng.take()) as i32).clamp(0, w.surface_side() as i32 - 1) as usize;
    let tz = (z as i32 + (dz * w.rng.take()) as i32).clamp(0, w.surface_side() as i32 - 1) as usize;
    if (tx, tz) == (x, z) {
        return Ok(());
    }
    let target = tz * w.surface_side() + tx;
    let value = w.material[target];
    let scattered = match value {
        0 => 40,
        1..=7 => 41,
        8..=15 => 42,
        16..=19 => 43,
        20..=23 => 44,
        28..=31 => 45,
        32..=35 => 46,
        36..=39 => 47,
        _ => value,
    };
    w.set_material(target, scattered);
    draw(w, tx, tz)?;
    let i = z * w.surface_side() + x;
    ensure!(
        (40..=47).contains(&w.material[i]),
        "Loose origin changed unexpectedly"
    );
    w.set_material(
        i,
        [0, 1, 12, 16, 20, 28, 32, 36][usize::from(w.material[i] - 40)],
    );
    draw(w, x, z)
}
pub fn mark(w: &mut World, point: V3, flag: u8, radius: f32, amount: f32) -> Result<()> {
    let d = &mut w.drawing;
    let delta = sub(point, d.camera);
    let distance = yxz(delta, d.depth_axis);
    if distance <= 0.0001 {
        return Ok(());
    }
    let sx = (yxz(delta, d.horizontal) / distance + 0.5) * d.scale;
    let sy = (yxz(delta, d.vertical) / distance + d.aspect * 0.5) * d.scale;
    let radius = (d.scale / distance) * radius;
    let depth = distance - 0.5;
    for (col, row) in rows(sx, sy, radius, d.width, d.rows) {
        let i = row * d.width + col;
        let z = i32::from(d.depth[i]);
        if flag == 3 {
            if amount <= w.rng.take() {
                continue;
            }
            if ((depth - 3.0) / d.depth_scale) as i32 > z
                || ((depth + 1.0) / d.depth_scale) as i32 <= z
            {
                continue;
            }
            let pixel = d.pixels[i];
            if pixel >= 144 {
                d.pixels[i] = pixel % 4 + 148;
                d.base[i] = 148;
            }
        } else {
            if (depth / d.depth_scale) as i32 > z {
                continue;
            }
            for value in 1..8 {
                if d.base[i] != d.light[value] {
                    continue;
                }
                let change = ((8 - value) as f32 * amount) as i32;
                if change > 0 {
                    let new = value + change as usize;
                    ensure!(new < 256, "Palette mark outside table");
                    let light = i32::from(d.light[value]);
                    let dark = i32::from(d.dark[value]);
                    let nl = i32::from(d.light[new]);
                    let nd = i32::from(d.dark[new]);
                    ensure!(dark != light, "Palette division by zero");
                    let shade = ((nd - nl) * (i32::from(d.pixels[i]) - light)) / (dark - light);
                    d.pixels[i] = (shade + nl) as u8;
                    d.base[i] = nl as u8;
                }
                break;
            }
        }
    }
    Ok(())
}
pub fn update(v: &Vehicle, w: &mut World, speed: f32) -> Result<()> {
    let drive = v.state.get(0xa0);
    let velocity = v.state.vec(0x64);
    let forward = v.basis(2);
    let up = v.basis(1);
    for wheel in 0..4 {
        let point = v.point(wheel);
        let load = v.state.get(0xa4 + 4 * wheel);
        let slip = v.state.get(0xbc + 4 * (wheel / 2));
        let flag = v.state.raw[0xe4 + wheel];
        if flag <= 1 {
            for (x, z) in rows(
                point[0] / w.drawing.cell,
                point[2] / w.drawing.cell,
                0.2 / w.drawing.cell,
                w.surface_side(),
                w.surface_side(),
            ) {
                let i = z * w.surface_side() + x;
                let value = w.material[i];
                if value >= 40 {
                    loose(w, x, z, load, v)?;
                    continue;
                }
                if value == 0 {
                    w.counters[wheel] = 0;
                    continue;
                }
                let old = i32::from(w.counters[wheel]);
                let (counter, q, fraction, boundary, kind);
                if !(8..28).contains(&value) {
                    let damping = ((drive.abs() + 40.0) * 0.0001) * (speed + 10.0);
                    fraction = 1.0 - 1.0 / (slip * load + 1.0);
                    counter =
                        (((old - (fraction * -75.0) as i32) as f32) / (damping + 1.0)) as i32 as u8;
                    q = (f32::from(counter) * load) * if value < 8 { 0.025 } else { 0.07 };
                    boundary = if value < 8 { 8 } else { (value / 4 + 1) * 4 };
                    kind = 3;
                } else if value < 16 {
                    let adjusted = if value < 12 { slip } else { slip * 3.0 };
                    fraction = 1.0 - 1.0 / (adjusted * load + 1.0);
                    counter = ((old - (fraction * -25.0) as i32) as f32 * 0.95) as i32 as u8;
                    q = (f32::from(counter) * load) * 0.05;
                    boundary = 16;
                    kind = 4;
                } else {
                    let amount = (slip * 0.5 + speed * 0.25) * load;
                    fraction = 1.0 - 1.0 / (amount + 1.0);
                    counter = ((old - (fraction * -30.0) as i32) as f32 * 0.95) as i32 as u8;
                    q = f32::from(counter) * 0.007;
                    boundary = (value / 4 + 1) * 4;
                    kind = if value < 20 {
                        5
                    } else if value < 24 {
                        6
                    } else {
                        7
                    };
                }
                // Keep the dry kernel path and RNG unchanged. Water inhibits
                // rubber buildup, while loose-surface wear/ruts stay native.
                let mut wear = (1.0 - 1.0 / (q + 1.0)) * f32::from(boundary - value);
                if kind == 3 && w.wetness > 0. {
                    wear *= crate::weather::dry_tyre_strength(
                        w.local_water.sample(0, point, w.wetness),
                    );
                }
                let change = wear as i32;
                w.counters[wheel] = counter;
                if counter > 150 {
                    let lifetime = (fraction * if kind == 4 { 50.0 } else { 200.0 }) as i32 as u8;
                    let motion = if kind == 3 {
                        velocity
                    } else {
                        let lift = w.rng.take() * 10.0;
                        add(
                            add(velocity, scale(sub(velocity, scale(forward, drive)), 0.5)),
                            scale(up, lift),
                        )
                    };
                    allocate(w, kind, lifetime, point, motion);
                    w.counters[wheel] = counter.wrapping_add(106);
                }
                if change != 0 {
                    w.set_material(i, (i32::from(value) + change) as u8);
                    draw(w, x, z)?;
                }
            }
        } else if flag == 2 {
            let damping = ((drive.abs() + 40.0) * 0.0001) * (speed + 10.0);
            let fraction = 1.0 - 1.0 / (slip * load + 1.0);
            let counter = ((i32::from(w.counters[wheel]) - (fraction * -75.0) as i32) as f32
                / (damping + 1.0)) as i32 as u8;
            w.counters[wheel] = counter;
            let mut amount = 1.0 - 1.0 / ((f32::from(counter) * load) * 0.025 + 1.0);
            if w.wetness > 0. {
                amount *= crate::weather::dry_tyre_strength(w.wetness);
            }
            mark(w, point, flag, 0.2, amount)?;
            if counter > 150 {
                allocate(w, 3, (fraction * 200.0) as i32 as u8, point, velocity);
                w.counters[wheel] = counter.wrapping_add(106);
            }
        } else if flag == 3 {
            let amount = (slip * 0.5 + speed * 0.25) * load;
            let fraction = 1.0 - 1.0 / (amount + 1.0);
            let counter =
                ((fraction * 30.0) as i32 - (f32::from(w.counters[wheel]) * -0.98) as i32) as u8;
            w.counters[wheel] = counter;
            if counter > 150 {
                let lift = w.rng.take() * 10.0;
                let motion = add(
                    add(velocity, scale(sub(velocity, scale(forward, drive)), 0.5)),
                    scale(up, lift),
                );
                allocate(w, 8, (fraction * 200.0) as i32 as u8, point, motion);
                w.counters[wheel] = counter.wrapping_add(106);
            }
            mark(w, point, flag, 0.5, amount)?;
        } else {
            anyhow::bail!("Unknown wheel flag");
        }
    }
    Ok(())
}
