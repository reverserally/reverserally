//! CPU picking in the same reflected coordinate system as the preview meshes.
use bevy::prelude::*;
use bevy_egui::egui;
use reverserally_editor_core::track_editor::Document;

#[derive(Clone, Copy)]
pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}
impl Ray {
    pub fn viewport(
        transform: Transform,
        rect: egui::Rect,
        aspect: f32,
        fov: f32,
        pos: egui::Pos2,
    ) -> Self {
        let ndc = (pos - rect.min) / rect.size() * 2. - egui::Vec2::splat(1.);
        let tan = (fov * 0.5).tan();
        Self {
            origin: transform.translation,
            direction: transform.rotation
                * Vec3::new(ndc.x * tan * aspect, -ndc.y * tan, -1.).normalize(),
        }
    }
    pub fn at(self, t: f32) -> Vec3 {
        self.origin + self.direction * t
    }
    pub fn plane(self, height: f32) -> Option<Vec3> {
        if self.direction.y.abs() < 1e-6 {
            return None;
        }
        let t = (height - self.origin.y) / self.direction.y;
        (t >= 0. && t.is_finite()).then(|| self.at(t))
    }
    pub fn triangle(self, [a, b, c]: [Vec3; 3]) -> Option<f32> {
        let e1 = b - a;
        let e2 = c - a;
        let p = self.direction.cross(e2);
        let det = e1.dot(p);
        if det.abs() < 1e-7 {
            return None;
        }
        let s = self.origin - a;
        let u = s.dot(p) / det;
        if !(0. ..=1.).contains(&u) {
            return None;
        }
        let q = s.cross(e1);
        let v = self.direction.dot(q) / det;
        if v < 0. || u + v > 1. {
            return None;
        }
        let t = e2.dot(q) / det;
        (t >= 0.01).then_some(t)
    }
    fn bounds(self, min: Vec3, max: Vec3, limit: f32) -> bool {
        let mut near = 0f32;
        let mut far = limit;
        for axis in 0..3 {
            let direction = self.direction[axis];
            let origin = self.origin[axis];
            if direction.abs() < 1e-7 {
                if origin < min[axis] || origin > max[axis] {
                    return false;
                }
            } else {
                let a = (min[axis] - origin) / direction;
                let b = (max[axis] - origin) / direction;
                near = near.max(a.min(b));
                far = far.min(a.max(b));
                if near > far {
                    return false;
                }
            }
        }
        true
    }
}

pub struct Object {
    pub index: usize,
    pub triangles: Vec<[Vec3; 3]>,
    pub min: Vec3,
    pub max: Vec3,
    pub selection_bounds: [Vec3; 8],
}
impl Object {
    /// Fit in the authored heading frame rather than around world X/Z axes.
    pub fn oriented_bounds(&self, heading: f32) -> [Vec3; 8] {
        let rotation = Quat::from_rotation_y(-heading.to_radians());
        let inverse = rotation.inverse();
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = -min;
        for &point in self.triangles.iter().flatten() {
            let local = inverse * point;
            min = min.min(local);
            max = max.max(local);
        }
        std::array::from_fn(|i| {
            rotation
                * Vec3::new(
                    if i & 1 == 0 { min.x } else { max.x },
                    if i & 2 == 0 { min.y } else { max.y },
                    if i & 4 == 0 { min.z } else { max.z },
                )
        })
    }

    pub fn fit_selection_bounds(&mut self, heading: f32, document: &Document) {
        self.selection_bounds = self.oriented_bounds(heading);
        // Scenery foundations can extend far underground. The editor box should
        // describe the visible object, while picking retains the complete mesh.
        for (i, corner) in self.selection_bounds.iter_mut().enumerate() {
            if i & 2 == 0 {
                corner.y = corner
                    .y
                    .max(terrain_height(document, [corner.x, -corner.z]))
                    .min(self.max.y);
            }
        }
    }

    pub fn new(index: usize, triangles: Vec<[Vec3; 3]>) -> Self {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = -min;
        for &point in triangles.iter().flatten() {
            min = min.min(point);
            max = max.max(point);
        }
        Self {
            index,
            triangles,
            min,
            max,
            selection_bounds: std::array::from_fn(|i| {
                Vec3::new(
                    if i & 1 == 0 { min.x } else { max.x },
                    if i & 2 == 0 { min.y } else { max.y },
                    if i & 4 == 0 { min.z } else { max.z },
                )
            }),
        }
    }
}

#[derive(Default)]
pub struct Scene {
    pub objects: Vec<Object>,
    pub terrain: Vec<[Vec3; 3]>,
    pub world_size: f32,
    pub water: f32,
}
impl Scene {
    pub fn ground(&self, ray: Ray) -> Option<Vec3> {
        self.terrain
            .iter()
            .filter_map(|&face| ray.triangle(face))
            .min_by(f32::total_cmp)
            .map(|t| ray.at(t))
    }
    /// Depth-tested triangles, not object centers or box-only hits. Foliage is double-sided.
    pub fn pick(&self, ray: Ray, water_visible: bool) -> Option<(usize, Vec3)> {
        let mut nearest = self
            .terrain
            .iter()
            .filter_map(|&t| ray.triangle(t))
            .fold(f32::INFINITY, f32::min);
        if water_visible
            && let Some(p) = ray.plane(self.water)
            && (0. ..=self.world_size).contains(&p.x)
            && (-self.world_size..=0.).contains(&p.z)
        {
            nearest = nearest.min((p - ray.origin).length());
        }
        let mut hit = None;
        for object in &self.objects {
            if !ray.bounds(object.min, object.max, nearest) {
                continue;
            }
            for &face in &object.triangles {
                if let Some(t) = ray.triangle(face)
                    && t < nearest
                {
                    nearest = t;
                    hit = Some((object.index, ray.at(t)));
                }
            }
        }
        hit
    }
}

pub fn terrain_height(document: &Document, position: [f32; 2]) -> f32 {
    document.terrain_height(position)
}

pub struct Move {
    pub index: usize,
    pub original: [f32; 2],
    pub position: [f32; 2],
    start: Vec3,
    pub offset: Vec3,
    press: egui::Pos2,
    pub moved: bool,
}

pub struct Rotate {
    pub index: usize,
    pub pivot: Vec3,
    pub original: f32,
    pub drag: reverserally_editor_core::track_editor::HeadingDrag,
}
impl Rotate {
    pub fn new(index: usize, pivot: Vec3, heading: f32, ray: Ray) -> Option<Self> {
        let p = ray.plane(pivot.y)? - pivot;
        Some(Self {
            index,
            pivot,
            original: heading,
            drag: reverserally_editor_core::track_editor::HeadingDrag::new(heading, [p.x, -p.z])?,
        })
    }
    pub fn update(&mut self, ray: Ray) {
        if let Some(p) = ray.plane(self.pivot.y) {
            let p = p - self.pivot;
            self.drag.update([p.x, -p.z]);
        }
    }
    pub fn transform(&self) -> Transform {
        let rotation = Quat::from_rotation_y(-(self.drag.heading - self.original).to_radians());
        Transform {
            rotation,
            translation: self.pivot - rotation * self.pivot,
            ..default()
        }
    }
}
impl Move {
    pub fn new(index: usize, original: [f32; 2], start: Vec3, press: egui::Pos2) -> Self {
        Self {
            index,
            original,
            position: original,
            start,
            offset: Vec3::ZERO,
            press,
            moved: false,
        }
    }
    pub fn update(&mut self, ray: Ray, pointer: egui::Pos2, document: &Document) {
        if !self.moved && pointer.distance(self.press) < 3. {
            return;
        }
        let Some(hit) = ray.plane(self.start.y) else {
            return;
        };
        let delta = hit - self.start;
        let position = [self.original[0] + delta.x, self.original[1] - delta.z]
            .map(|v| v.clamp(0., document.size()));
        if !position.iter().all(|v| v.is_finite()) {
            return;
        }
        self.position = position;
        self.moved = true;
        self.offset = Vec3::new(
            position[0] - self.original[0],
            terrain_height(document, position) - terrain_height(document, self.original),
            self.original[1] - position[1],
        );
    }
}

pub fn project(
    transform: Transform,
    rect: egui::Rect,
    aspect: f32,
    fov: f32,
    point: Vec3,
) -> Option<egui::Pos2> {
    let p = transform.rotation.inverse() * (point - transform.translation);
    if p.z >= -0.01 {
        return None;
    }
    let scale = -p.z * (fov * 0.5).tan();
    Some(rect.min + egui::vec2(p.x / (scale * aspect) + 1., 1. - p.y / scale) * 0.5 * rect.size())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn face(y: f32) -> [Vec3; 3] {
        [
            Vec3::new(0., y, 0.),
            Vec3::new(10., y, 0.),
            Vec3::new(0., y, -10.),
        ]
    }
    #[test]
    fn picking_uses_nearest_triangle_and_respects_terrain_and_water_depth() {
        let ray = Ray {
            origin: Vec3::new(2., 10., -2.),
            direction: -Vec3::Y,
        };
        let mut scene = Scene {
            world_size: 20.,
            water: 7.,
            objects: vec![
                Object::new(7, vec![face(2.)]),
                Object::new(19, vec![face(5.)]),
            ],
            ..default()
        };
        assert_eq!(scene.pick(ray, false).unwrap().0, 19);
        assert!(scene.pick(ray, true).is_none());
        scene.terrain.push(face(6.));
        assert!(scene.pick(ray, false).is_none());
        scene.terrain.clear();
        let miss = Ray {
            origin: Vec3::new(9., 10., -9.),
            ..ray
        };
        assert!(
            scene.pick(miss, false).is_none(),
            "Inside the AABB but outside the mesh"
        );
        assert!(
            scene
                .pick(
                    Ray {
                        direction: Vec3::Y,
                        ..ray
                    },
                    false
                )
                .is_none()
        );
    }
}
