//! World-anchored desktop/browser directional shadow projection. Presentation only.
use bevy::{
    light::{CascadeShadowConfig, cascade::Cascade},
    prelude::*,
};

#[derive(Clone, Copy, Resource)]
pub struct Bounds(pub Vec3, pub Vec3);

impl Bounds {
    pub fn padded(self, margin: f32) -> Self {
        Self(self.0 - Vec3::splat(margin), self.1 + Vec3::splat(margin))
    }

    pub fn include(&mut self, point: Vec3) {
        self.0 = self.0.min(point);
        self.1 = self.1.max(point);
    }

    /// Fit the shadow texture to the world, independently of the viewing camera.
    pub fn cascade(&self, rotation: Quat, texture_size: usize) -> Cascade {
        let world_from_light = Mat4::from_quat(rotation);
        let light_from_world = world_from_light.transpose();
        // A bounding sphere keeps scale and depth independent of the light
        // angle. Refitting a rounded light-space box resizes the whole map
        // during the day/night cycle, even with a stationary scene/camera.
        let diameter = (self.1 - self.0).length().ceil().max(1.);
        let texel_size = diameter / texture_size as f32;
        // Rotate continuously about the fixed world center. Texel snapping
        // here jumps by whole texels as a moving sun rotates the grid.
        let center =
            light_from_world.transform_point3((self.0 + self.1) * 0.5) + Vec3::Z * (diameter * 0.5);
        let cascade_from_world = Mat4::from_cols(
            light_from_world.x_axis,
            light_from_world.y_axis,
            light_from_world.z_axis,
            (-center).extend(1.),
        );
        let world_from_cascade = Mat4::from_cols(
            world_from_light.x_axis,
            world_from_light.y_axis,
            world_from_light.z_axis,
            world_from_light * center.extend(1.),
        );
        // Bevy uses right-handed reverse Z: max light-space Z is the near plane.
        let clip_from_cascade = Mat4::from_cols(
            Vec4::new(2. / diameter, 0., 0., 0.),
            Vec4::new(0., 2. / diameter, 0., 0.),
            Vec4::new(0., 0., diameter.recip(), 0.),
            Vec4::new(0., 0., 1., 1.),
        );
        Cascade {
            world_from_cascade,
            clip_from_cascade,
            clip_from_world: clip_from_cascade * cascade_from_world,
            texel_size,
        }
    }
    pub fn shadows(&self, camera: &Transform) -> CascadeShadowConfig {
        let mut near = f32::INFINITY;
        let mut far = f32::NEG_INFINITY;
        for x in [self.0.x, self.1.x] {
            for y in [self.0.y, self.1.y] {
                for z in [self.0.z, self.1.z] {
                    let depth = (Vec3::new(x, y, z) - camera.translation).dot(*camera.forward());
                    near = near.min(depth);
                    far = far.max(depth);
                }
            }
        }
        // One stable cascade covers this compact scene, including distant
        // authored/overview cameras. Padding retains nearby shadow casters.
        CascadeShadowConfig {
            minimum_distance: (near - 8.).max(0.1),
            bounds: vec![(far + 8.).max((near - 8.).max(0.1) + 1.)],
            overlap_proportion: 0.,
        }
    }
}
