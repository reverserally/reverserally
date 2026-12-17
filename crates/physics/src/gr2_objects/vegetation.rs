//! RR's irregular leaf-card canopies, fitted to measured GR2 envelopes.
//! Seasonal colours and all visual randomness remain independent of physics.
use super::{Builder, Paint, V3, shapes::tube};
use std::collections::HashSet;

struct Random(u32);
impl Random {
    fn placement(b: &Builder<'_>) -> Self {
        let mut seed = 0x811c9dc5_u32 ^ u32::from(b.object.kind);
        for value in b.object.position {
            seed = (seed ^ value.to_bits()).wrapping_mul(0x01000193);
        }
        Self(seed)
    }
    fn range(&mut self, low: f32, high: f32) -> f32 {
        self.0 = self.0.wrapping_add(0x9e3779b9);
        let mut value = self.0;
        value = (value ^ (value >> 16)).wrapping_mul(0x21f0aaad);
        value = (value ^ (value >> 15)).wrapping_mul(0x735a2d97);
        low + (high - low) * (((value ^ (value >> 15)) >> 8) as f32 / 16777216.)
    }
}

fn canopy(b: &mut Builder<'_>, source: u8, paint: u32) {
    let (kind, bottom) = match source {
        30 => (4, 0.70),
        31 => (19, 0.18),
        32 => (5, 0.30),
        33 => (20, 0.45),
        34 => (6, 0.),
        37 => (5, 0.28),
        _ => unreachable!(),
    };
    let mut rng = Random::placement(b);
    let mut leaves = crate::scenery_native::foliage_template(kind, rng.0);
    let mut faces = HashSet::new();
    // Match RR's GR1 variation pass: remove broadleaf back-face pairs, but
    // retain repeated front faces so each receives its own leaf variation.
    // Conifer pairs become distinct needles through the same jitter as GR1.
    let mut index = 0;
    leaves.retain(|leaf| {
        let keep = !matches!(kind, 5 | 6) || index % 2 == 0;
        index += 1;
        if kind != 4 {
            return keep;
        }
        let mut key: [[u32; 3]; 3] = std::array::from_fn(|i| leaf.points[i].map(f32::to_bits));
        key.sort_unstable();
        faces.insert((leaf.color, key))
    });
    let yaw = rng.range(0., std::f32::consts::TAU);
    let (sin, cos) = yaw.sin_cos();
    let mut low = [f32::INFINITY; 3];
    let mut high = [f32::NEG_INFINITY; 3];
    for leaf in &mut leaves {
        let center: V3 =
            std::array::from_fn(|i| leaf.points.iter().map(|p| p[i]).sum::<f32>() / 3.);
        // Same scale of leaf spread/jitter as RR's GR1 canopy variation. Fit
        // afterwards so variation never expands the measured GR2 footprint.
        let offset = [
            rng.range(-0.35, 0.35),
            rng.range(-0.2, 0.2),
            rng.range(-0.35, 0.35),
        ];
        let spread = rng.range(1.05, 1.3);
        for p in &mut leaf.points {
            let local: V3 =
                std::array::from_fn(|i| center[i] + (p[i] - center[i]) * spread + offset[i]);
            let x = local[0] - 100.;
            let z = local[2] - 100.;
            *p = [x * cos + z * sin, local[1], z * cos - x * sin];
            for i in 0..3 {
                low[i] = low[i].min(p[i]);
                high[i] = high[i].max(p[i]);
            }
        }
    }
    for leaf in leaves {
        let fit = |p: V3| {
            let mut p: V3 = std::array::from_fn(|i| (p[i] - low[i]) / (high[i] - low[i]));
            p[1] = bottom + p[1] * (1. - bottom);
            p
        };
        // Ordinary foliage shares GR1's palette greens. Snow and blossoms
        // retain explicit GR2 style colours, without recolouring the bark.
        let colour = if paint == Paint::Green.rgb() {
            leaf.color
        } else {
            paint
        };
        b.tri(
            fit(leaf.points[0]),
            fit(leaf.points[1]),
            fit(leaf.points[2]),
            colour,
        );
    }
}

pub(super) fn generate(b: &mut Builder<'_>, source: u8, style: u8, paint: u32) {
    let wood = Paint::Wood.rgb();
    let cut = Paint::Straw.rgb();
    if source == 104 {
        if style == 0 {
            tube(b, [0.5, 0.5, 0.], [0.5, 0.5, 1.], [0.5; 2], wood, cut);
        } else {
            for (x, y, r) in [
                (0.2, 0.2, 0.2),
                (0.6, 0.2, 0.2),
                (0.8, 0.2, 0.2),
                (0.4, 0.53, 0.2),
                (0.7, 0.53, 0.2),
                (0.5, 0.8, 0.2),
            ] {
                tube(b, [x, y, 0.], [x, y, 1.], [r; 2], wood, cut);
            }
        }
        return;
    }
    if source == 34 {
        canopy(b, source, paint);
        return;
    }
    let trunk = if source == 32 {
        Paint::White.rgb()
    } else {
        wood
    };
    if style == 1 {
        tube(b, [0.5, 0., 0.5], [0.5, 1., 0.5], [0.5, 0.42], trunk, cut);
        return;
    }
    if source != 36 {
        // Keep the trunk on the placement pivot, even for asymmetric crowns.
        // Slender squared trunks match RR's existing GR1 trees.
        let size = b.bounds.size();
        let x = -b.bounds.min[0] / size[0];
        let z = -b.bounds.min[2] / size[2];
        let rx = (0.3 / size[0]).min(0.045);
        let rz = (0.3 / size[2]).min(0.045);
        b.cuboid([x - rx, 0., z - rz], [x + rx, 0.86, z + rz], trunk);
        if source == 32 {
            for y in [0.06, 0.14, 0.23] {
                b.cuboid(
                    [x - rx * 1.01, y, z - rz * 1.01],
                    [x + rx * 1.01, y + 0.008, z + rz * 1.01],
                    Paint::Black.rgb(),
                );
            }
        }
        canopy(b, source, paint);
        return;
    }
    tube(
        b,
        [0.5, 0., 0.5],
        [0.5, 0.95, 0.5],
        [0.045, 0.025],
        trunk,
        wood,
    );
    tube(
        b,
        [0.5, 0.85, 0.5],
        [0.53, 1., 0.53],
        [0.025, 0.],
        wood,
        wood,
    );
    for (i, tip) in [
        [0., 0.67, 0.5],
        [1., 0.76, 0.5],
        [0.5, 0.61, 0.],
        [0.5, 0.89, 1.],
    ]
    .into_iter()
    .enumerate()
    {
        let joint = [0.5, 0.27 + i as f32 * 0.1, 0.5];
        tube(b, joint, tip, [0.035, 0.], wood, wood);
    }
}

#[cfg(test)]
mod tests {
    use crate::scenery_native::{Object, Terrain, generate};

    #[test]
    fn foliage_is_stable_per_placement_and_does_not_advance_gr1_visual_rng() {
        let terrain = Terrain {
            world_size: 200.,
            heights: vec![0; 4096],
            water_level: 0.,
        };
        let gr1: Vec<_> = [4, 5, 6, 19, 20]
            .into_iter()
            .enumerate()
            .map(|(i, kind)| Object {
                kind,
                style: 0,
                position: [20. + i as f32 * 25., 0., 30.],
                axis: [1., 0., 0.],
            })
            .collect();
        let gr2: Vec<_> = [30, 31, 32, 33, 34, 37]
            .into_iter()
            .enumerate()
            .map(|(i, source)| Object {
                kind: 128 + source,
                style: 0,
                position: [25. + i as f32 * 25., 0., 60.],
                axis: [0., 0., 1.],
            })
            .collect();
        let mut mixed = gr2.clone();
        mixed.extend(gr1.iter().cloned());
        mixed.reverse();
        let result = generate(&terrain, &mixed).unwrap();
        for object in &gr2 {
            let alone = generate(&terrain, std::slice::from_ref(object)).unwrap();
            let together: Vec<_> = result
                .iter()
                .filter(|p| p.kind == object.kind)
                .cloned()
                .collect();
            assert_eq!(alone, together);
            let count = alone.iter().filter(|p| p.shape == "triangle").count();
            assert!(count >= 50);
            if matches!(object.kind, 160 | 165) {
                assert_eq!(count, 400, "Keep RR's full broadleaf canopy density");
            }
        }
        let mut interleaved = Vec::new();
        for (old, new) in gr1.iter().zip(&gr2) {
            interleaved.extend([old.clone(), new.clone()]);
        }
        let mixed_old: Vec<_> = generate(&terrain, &interleaved)
            .unwrap()
            .into_iter()
            .filter(|p| p.kind < 128)
            .collect();
        assert_eq!(generate(&terrain, &gr1).unwrap(), mixed_old);

        let mut moved = gr2[2].clone();
        moved.position[0] += 10.;
        let original = generate(&terrain, &gr2[2..3]).unwrap();
        let mut different = generate(&terrain, &[moved]).unwrap();
        for p in different.iter_mut().filter(|p| p.shape == "triangle") {
            for point in &mut p.points {
                point[0] -= 10.;
            }
        }
        assert_ne!(
            original
                .iter()
                .filter(|p| p.shape == "triangle")
                .collect::<Vec<_>>(),
            different
                .iter()
                .filter(|p| p.shape == "triangle")
                .collect::<Vec<_>>()
        );
    }
}
