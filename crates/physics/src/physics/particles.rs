//! Particle-major evolution and renderer-cadence RNG draws, owned by simulation.
use super::{math::*, world::World};
use anyhow::{Result, ensure};
pub fn update(w: &mut World, steps: usize) -> Result<()> {
    ensure!(steps <= 1000, "Particle cadence exceeds bound");
    for p in &mut w.particles {
        if p.raw[1] == 0 {
            continue;
        }
        let kind = p.raw[0];
        ensure!(kind <= 8, "Unsupported active particle type");
        let mut pos = p.vec(4);
        let mut vel = p.vec(16);
        for _ in 0..steps {
            if p.raw[1] == 0 {
                break;
            }
            if [1, 4, 8].contains(&kind) {
                vel = add(
                    scale(vel, if kind == 4 { 0.95 } else { 0.98 }),
                    divide(w.acceleration, 100.0),
                );
            } else {
                vel = scale(vel, if kind == 7 { 0.9 } else { 0.95 });
                let width = if kind == 2 { 6.0 } else { 2.0 };
                let half = if kind == 2 { 3.0 } else { 1.0 };
                vel[0] += w.rng.take() * width - half;
                vel[1] += w.rng.take()
                    - match kind {
                        0 | 2 => 0.2,
                        3 => 0.3,
                        _ => 0.5,
                    };
                vel[2] += w.rng.take() * width - half;
            }
            pos = add(pos, divide(vel, 100.0));
            p.raw[1] -= 1;
        }
        if kind != 0 && yxz(sub(pos, w.drawing.camera), w.drawing.depth_axis) > 0.0001 {
            if kind == 1 {
                if w.water > pos[1] {
                    pos[1] = w.water;
                    vel = [0.0; 3];
                }
                for _ in 0..=p.raw[1].isqrt() {
                    w.rng.take();
                }
            } else if w.water > pos[1] {
                p.raw[1] = 0;
            }
        }
        p.set_vec(4, pos);
        p.set_vec(16, vel);
    }
    Ok(())
}
