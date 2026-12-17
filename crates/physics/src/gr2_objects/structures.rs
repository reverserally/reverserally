//! Gates, flagpoles and gantries, including procedural flag patterns.
use super::{Builder, Paint, shapes::ground};

pub(super) fn generate(b: &mut Builder<'_>, source: u8, style: u8, paint: u32) {
    match source {
        15 => {
            b.cuboid([0., 0., 0.9], [1., 1., 1.], paint);
            for y in [0.35, 0.62, 0.88] {
                b.cuboid([0.22, y, 0.], [0.78, y + 0.08, 0.95], paint);
            }
            for z in [0., 0.3, 0.6] {
                b.cuboid([0.3, 0.35, z], [0.7, 0.96, z + 0.035], paint);
            }
        }
        51 => {
            // Pole remains at the measured source pivot, flag extends toward -Z.
            let x = (-b.bounds.min[0]) / b.bounds.size()[0];
            let z = (-b.bounds.min[2]) / b.bounds.size()[2];
            let g = ground(b);
            let dx = 0.08 / b.bounds.size()[0];
            let dz = 0.08 / b.bounds.size()[2];
            b.cuboid(
                [x - dx, 0., z - dz],
                [x + dx, 1., z + dz],
                Paint::Grey.rgb(),
            );
            b.cuboid([0., 0., z - 0.125], [1., g + 0.025, 1.], Paint::Grey.rgb());
            // Flat rest cloth; rendering waves it without touching native state.
            // Eighteen columns put the Nordic cross at 5:3:10 from the hoist.
            let rows: &[f32] = match style {
                0 => &[0., 4. / 11., 7. / 11., 1.],
                1 => &[0., 1. / 3., 2. / 3., 1.],
                _ => &[0., 1.],
            };
            for (row, heights) in rows.windows(2).enumerate() {
                for col in 0..18 {
                    let z0 = (z - dz) * (1. - col as f32 / 18.);
                    let z1 = (z - dz) * (1. - (col + 1) as f32 / 18.);
                    let low = 0.76 + heights[0] * 0.225;
                    let high = 0.76 + heights[1] * 0.225;
                    let color = match style {
                        0 if row == 1 || (5..8).contains(&col) => 0x01002f6c,
                        0 => 0x01ffffff,
                        1 if (row + col / 3) % 2 == 0 => Paint::Black.rgb(),
                        1 => Paint::White.rgb(),
                        _ => paint,
                    };
                    b.quad(
                        [x, low, z0],
                        [x, high, z0],
                        [x, high, z1],
                        [x, low, z1],
                        color,
                    );
                }
            }
        }
        93 => {
            let g = ground(b);
            for z in [0., 0.95] {
                b.cuboid([0.12, 0., z], [0.88, 1., z + 0.05], paint);
            }
            let bottom = (7.93 - b.bounds.min[1]) / b.bounds.size()[1];
            // Leave a real gap behind each panel on both faces. Keep the outer
            // envelope unchanged; coplanar boxes used to fight with the beam.
            b.cuboid([0.02, bottom, 0.], [0.98, 1., 1.], paint);
            for z in [0.15, 0.35, 0.55, 0.75] {
                for x in [0., 0.99] {
                    b.cuboid(
                        [x, bottom + 0.04, z],
                        [x + 0.01, 0.95, z + 0.1],
                        Paint::White.rgb(),
                    );
                }
            }
            // No mesh or collider spans the roadway below the overhead beam.
            debug_assert!(bottom > g);
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{gr2_objects, scenery_native::Object};

    #[test]
    fn flag_styles_have_the_requested_patterns_and_fixed_colliders() {
        let spec = gr2_objects::source(51).unwrap();
        let paints = [
            Paint::Red,
            Paint::Orange,
            Paint::Yellow,
            Paint::Green,
            Paint::Blue,
            Paint::Purple,
            Paint::Black,
            Paint::White,
        ];
        for style in 0..10 {
            let mut out = Vec::new();
            gr2_objects::generate(
                &Object {
                    kind: 179,
                    style,
                    position: [0.; 3],
                    axis: [0., 0., 1.],
                },
                &mut out,
            )
            .unwrap();
            assert_eq!(
                spec.styles[style as usize].colliders(),
                spec.styles[0].colliders()
            );
            let cloth: Vec<_> = out.iter().filter(|p| p.shape == "triangle").collect();
            assert!(!cloth.is_empty());
            for p in cloth {
                let y = p.points.iter().map(|p| p[1]).sum::<f32>() / 3.;
                let z = p.points.iter().map(|p| p[2]).sum::<f32>() / 3.;
                let u = (-z - 0.08) / 3.70;
                let v = (y - (-0.4 + 11.48 * 0.76)) / (11.48 * 0.225);
                let expected = match style {
                    0 if (5. / 18. ..8. / 18.).contains(&u)
                        || (4. / 11. ..7. / 11.).contains(&v) =>
                    {
                        0x01002f6c
                    }
                    0 => 0x01ffffff,
                    1 if ((u * 6.) as usize + (v * 3.) as usize).is_multiple_of(2) => {
                        Paint::Black.rgb()
                    }
                    1 => Paint::White.rgb(),
                    _ => paints[style as usize - 2].rgb(),
                };
                assert_eq!(p.color, expected, "style {style}, u={u}, v={v}");
            }
        }
    }

    #[test]
    fn all_gantries_have_white_panels_clear_of_both_beam_faces() {
        for style in 0..3 {
            let mut out = Vec::new();
            gr2_objects::generate(
                &Object {
                    kind: 221,
                    style,
                    position: [0.; 3],
                    axis: [0., 0., 1.],
                },
                &mut out,
            )
            .unwrap();
            let panels: Vec<_> = out
                .iter()
                .filter(|p| p.color == Paint::White.rgb())
                .collect();
            assert_eq!(panels.len(), 8);
            assert!(!out.iter().any(|p| p.color == Paint::Black.rgb()));
            for panel in panels {
                assert!(panel.points[0][0].abs() - panel.points[1][0].abs() > 0.96);
                assert!(out.iter().any(|other| other.color == panel.color
                    && other.points[0][0] == -panel.points[0][0]
                    && other.points[0][2] == panel.points[0][2]));
            }
        }
    }
}
