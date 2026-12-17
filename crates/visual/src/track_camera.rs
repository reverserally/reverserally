//! Authored track camera shared by the game and editor.
use bevy::prelude::*;
pub use reverserally_engine::track_camera_data::{Framing, TrackCamera, height_offset};

pub trait TrackCameraFrame {
    fn frame(&self, aspect: f32, zoom_scale: f32) -> (Transform, Projection);
}

impl TrackCameraFrame for TrackCamera {
    fn frame(&self, aspect: f32, zoom_scale: f32) -> (Transform, Projection) {
        let aspect = aspect.max(0.1);
        let ratio = 1. / aspect;
        let (sa, ca) = self.angle.to_radians().sin_cos();
        let (sr, cr) = self.rotation.to_radians().sin_cos();
        // Original coordinates: right, screen-down, and viewing direction.
        let right = Vec3::new(cr, 0., sr);
        let down = Vec3::new(sr * sa, -ca, -cr * sa);
        let forward = Vec3::new(-sr * ca, -sa, cr * ca);
        let mirror = |v: Vec3| Vec3::new(v.x, v.y, -v.z);
        if let Framing::Gr2 { center_height } = self.framing {
            // GR2 UpdateCameraPosition (0x1805ab90f..0x1805ac183): the
            // height offset is relative to a centered camera, not GR1's
            // asymmetric corner fit. Zoom is an authored distance multiplier.
            let center = Vec3::new(
                (self.size * 0.5).floor(),
                center_height,
                (self.size * 0.5).floor(),
            );
            let distance = self.size * self.zoom.max(0.01) * (100. / 55.) * zoom_scale;
            let eye = center - forward * distance - down * height_offset(self.height);
            // Fixed vertical FOV on wide windows; preserve the 16:11
            // horizontal FOV below that aspect ratio.
            let half_fov = 15_f32.to_radians();
            let fov = 2. * (half_fov.tan() * ((16. / 11.) / aspect).max(1.)).atan();
            return (
                Transform::from_translation(mirror(eye)).looking_to(mirror(forward), mirror(-down)),
                Projection::Perspective(PerspectiveProjection {
                    fov,
                    aspect_ratio: aspect,
                    near: 0.1,
                    far: 5000.,
                    ..default()
                }),
            );
        }
        let Framing::Gr1 { corner_heights } = self.framing else {
            unreachable!()
        };
        let corners = [
            (0., 0.),
            (self.size, 0.),
            (0., self.size),
            (self.size, self.size),
        ]
        .map(|(x, z)| Vec3::new(x, 0., z));
        let points: [Vec3; 4] = std::array::from_fn(|i| {
            let p = corners[i] + Vec3::Y * (corner_heights[i] + 2.);
            Vec3::new(p.dot(right), p.dot(down), p.dot(forward))
        });
        let (mut depth_x, mut depth_y, mut center_x, mut center_y) = (0.0_f32, 0.0_f32, 0., 0.);
        // Pairwise frustum constraints match the GR1 camera.
        for i in 0..4 {
            for j in i + 1..4 {
                let (a, b) = (points[i], points[j]);
                let depth = (a.z + b.z) * 0.5 - (a.x - b.x).abs();
                if depth < depth_x {
                    depth_x = depth;
                    let left = if b.x > a.x { a } else { b };
                    center_x = left.x + (left.z - depth) * 0.5;
                }
                let depth = (a.z + b.z) * 0.5 - (a.y - b.y).abs() / (ratio * 11. / 12.);
                if depth < depth_y {
                    depth_y = depth;
                    let top = if b.y > a.y { a } else { b };
                    center_y = top.y + (top.z - depth) * ratio * 0.5;
                }
            }
        }
        let mut zoom = self.zoom.max(0.01);
        if zoom < 1. {
            if ratio > 0.75 {
                zoom += (ratio * 4. / 3. - 1.) * (1. - zoom) * sa;
            } else if ratio < 0.75 {
                zoom += (1. - ratio * 4. / 3.) * (1. - zoom) * ca / (1. - ca).max(1e-6);
            }
            zoom = zoom.min(1.);
        }
        let eye =
            right * center_x + down * center_y + forward * depth_x.min(depth_y) * zoom * zoom_scale;
        let pose =
            Transform::from_translation(mirror(eye)).looking_to(mirror(forward), mirror(-down));
        (
            pose,
            Projection::Perspective(PerspectiveProjection {
                // Legacy screen x = width * (x/depth + 0.5): fixed horizontal FOV.
                fov: 2. * (0.5 / aspect).atan(),
                aspect_ratio: aspect,
                near: 0.1,
                far: 5000.,
                ..default()
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_camera_matches_original_loader_reference_positions() {
        // The expected values already reflect Z into renderer coordinates.
        for (angle, rotation, zoom, size, corner_heights, positions) in [
            (
                58.,
                20.,
                0.90,
                100.,
                [6.4; 4],
                [
                    [73.63379, 120.44272, 38.08383],
                    [78.79243, 148.585_7, 52.25707],
                    [73.05251, 99.03123, 36.48679],
                ],
            ),
            (
                50.,
                -90.,
                0.83,
                100.,
                [9.15; 4],
                [
                    [-34.97677, 88.25431, -50.],
                    [-37.88434, 94.84441, -50.],
                    [-49.22445, 90.65069, -50.],
                ],
            ),
            (
                60.,
                0.,
                1.02,
                70.,
                [5.9, 5.9, 6.4, 5.75],
                [
                    [35., 81.55716, 18.06055],
                    [35., 97.73969, 26.15621],
                    [35., 77.92604, 21.785],
                ],
            ),
        ] {
            let track = TrackCamera {
                angle,
                rotation,
                zoom,
                height: 100,
                size,
                framing: Framing::Gr1 { corner_heights },
            };
            for (aspect, expected) in [4. / 3., 1.6, 0.75].into_iter().zip(positions) {
                let (pose, projection) = track.frame(aspect, 1.);
                assert!(
                    (pose.translation - Vec3::from(expected)).length() < 0.0001,
                    "angle {angle}, aspect {aspect}: {:?} != {expected:?}",
                    pose.translation
                );
                let Projection::Perspective(p) = projection else {
                    panic!("expected perspective");
                };
                assert!(((p.fov * 0.5).tan() * aspect - 0.5).abs() < 1e-6);
                let (sr, cr) = rotation.to_radians().sin_cos();
                assert!((pose.rotation * Vec3::X - Vec3::new(cr, 0., -sr)).length() < 1e-5);
            }
        }
    }
}
