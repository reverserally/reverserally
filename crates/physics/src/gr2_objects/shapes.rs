//! Small, original unit-space primitives shared by the GR2 recipes.
use super::{Builder, V3};
use crate::physics::math::{cross, divide, sub, xyz};

pub(super) fn tube(
    b: &mut Builder<'_>,
    start: V3,
    end: V3,
    radius: [f32; 2],
    paint: u32,
    cap: u32,
) {
    tube_with_caps(b, start, end, radius, paint, cap, [true; 2]);
}

pub(super) fn tube_with_caps(
    b: &mut Builder<'_>,
    start: V3,
    end: V3,
    radius: [f32; 2],
    paint: u32,
    cap: u32,
    caps: [bool; 2],
) {
    let direction = sub(end, start);
    let axis = divide(direction, xyz(direction, direction).sqrt());
    let right = cross(
        axis,
        if axis[1].abs() > 0.9 {
            [0., 0., 1.]
        } else {
            [0., 1., 0.]
        },
    );
    let right = divide(right, xyz(right, right).sqrt());
    let up = cross(axis, right);
    let ring = |center: V3, r: f32, i: usize| {
        let a = i as f32 * std::f32::consts::TAU / 8.;
        std::array::from_fn(|j| center[j] + r * (a.cos() * right[j] + a.sin() * up[j]))
    };
    for i in 0..8 {
        let a = ring(start, radius[0], i);
        let c = ring(start, radius[0], i + 1);
        let d = ring(end, radius[1], i + 1);
        let e = ring(end, radius[1], i);
        if radius[1] == 0. {
            b.tri(a, c, end, paint);
        } else {
            b.quad(a, c, d, e, paint);
        }
        if radius[0] > 0. && caps[0] {
            b.tri(start, c, a, cap);
        }
        if radius[1] > 0. && caps[1] {
            b.tri(end, e, d, cap);
        }
    }
}

/// Visible-ground fraction; buried foundations retain their measured depth.
pub(super) fn ground(b: &Builder<'_>) -> f32 {
    (-b.bounds.min[1] / b.bounds.size()[1]).clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{gr2_objects::Bounds, scenery_native::Object};
    #[test]
    fn closed_shapes_have_outward_normals_and_finite_faces() {
        let object = Object {
            kind: 158,
            style: 0,
            position: [0.; 3],
            axis: [0., 0., 1.],
        };
        for shape in 0..2 {
            let mut out = Vec::new();
            let mut b = Builder {
                object: &object,
                bounds: Bounds {
                    min: [0.; 3],
                    max: [1.; 3],
                },
                out: &mut out,
            };
            match shape {
                0 => tube(&mut b, [0.5, 0., 0.5], [0.5, 1., 0.5], [0.5; 2], 0, 0),
                _ => tube(&mut b, [0.5, 0., 0.5], [0.5, 1., 0.5], [0.5, 0.], 0, 0),
            }
            for p in out {
                let [a, b, c] = p.points.as_slice() else {
                    panic!("Triangle")
                };
                let normal = cross(sub(*b, *a), sub(*c, *a));
                let middle = std::array::from_fn(|i| (a[i] + b[i] + c[i]) / 3.);
                let center = if shape == 1 {
                    [0.5, 0.25, 0.5]
                } else {
                    [0.5; 3]
                };
                assert!(xyz(normal, sub(middle, center)) > 0.);
            }
        }
    }
}
