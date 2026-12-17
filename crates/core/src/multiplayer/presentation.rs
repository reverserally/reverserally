//! Presentation-only corrections, shared by the car and its camera target.
use crate::collision_scene::{Scene, render::Moving};
use bevy::prelude::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct SceneCorrection(BTreeMap<Moving, Vec3>);
impl SceneCorrection {
    pub fn apply(&self, entity: &Moving, position: Vec3) -> Vec3 {
        position + self.0.get(entity).copied().unwrap_or_default()
    }
    pub fn decay(&mut self, elapsed: f64) {
        let retained = (-elapsed.max(0.) / 0.1).exp() as f32;
        for offset in self.0.values_mut() {
            *offset *= retained;
        }
    }
    pub fn reconcile(&mut self, before: (&Scene, &Scene, f32), after: (&Scene, &Scene, f32)) {
        let entities = after.0.objects.iter().map(|o| Moving::Object(o.id)).chain(
            after
                .0
                .pits
                .iter()
                .flat_map(|p| (0..8).map(move |member| Moving::Crew(p.id, member))),
        );
        for entity in entities {
            if let (Some(a), Some(b)) = (
                entity.translation(before.0, Some(before.1), before.2, None),
                entity.translation(after.0, Some(after.1), after.2, None),
            ) {
                *self.0.entry(entity).or_default() += a - b;
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Correction {
    translation: Vec3,
    rotation: Quat,
}

impl Correction {
    pub fn apply(&self, pose: Transform) -> Transform {
        Transform {
            translation: pose.translation + self.translation,
            rotation: (self.rotation * pose.rotation).normalize(),
            ..pose
        }
    }

    pub fn reconcile(&mut self, before: Transform, after: Transform) {
        self.translation += before.translation - after.translation;
        self.rotation = (self.rotation * before.rotation * after.rotation.inverse()).normalize();
    }

    pub fn decay(&mut self, elapsed: f64) {
        let retained = (-elapsed.max(0.) / 0.1).exp() as f32;
        self.translation *= retained;
        self.rotation = Quat::IDENTITY.slerp(self.rotation, retained).normalize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crew_reconciliation_preserves_visible_position_and_decays_on_the_car_clock() {
        use reverserally_engine::session::scene::Pit;
        let scene = |tick, x| Scene {
            schema: "collision-scene-v1".into(),
            generation: 0,
            tick,
            objects: vec![],
            pits: vec![Pit {
                id: 0,
                members: [[x, 1., 0.]; 8],
            }],
            effects: vec![],
        };
        let a = scene(99, 9.);
        let b = scene(100, 10.);
        let c = scene(99, 3.);
        let d = scene(100, 4.);
        let entity = Moving::Crew(0, 0);
        let before = entity.translation(&b, Some(&a), 0.5, None).unwrap();
        let after = entity.translation(&d, Some(&c), 0.5, None).unwrap();
        let mut correction = SceneCorrection::default();
        correction.reconcile((&b, &a, 0.5), (&d, &c, 0.5));
        assert_eq!(correction.apply(&entity, after), before);
        correction.decay(0.1 * std::f64::consts::LN_2);
        assert!(
            correction
                .apply(&entity, after)
                .distance((before + after) * 0.5)
                < 1e-5
        );
        assert_eq!(d.pits[0].members[0], [4., 1., 0.]);
    }

    fn assert_pose(a: Transform, b: Transform) {
        assert!(a.translation.distance(b.translation) < 1e-5);
        assert!(a.rotation.dot(b.rotation).abs() > 0.99999);
    }

    #[test]
    fn repeated_large_position_and_rotation_corrections_preserve_visible_pose() {
        let first = Transform::from_xyz(10., 2., 5.).with_rotation(Quat::from_rotation_y(0.7));
        let second = Transform::from_xyz(6., 3., -1.).with_rotation(Quat::from_rotation_z(-0.9));
        let third = Transform::from_xyz(18., 4., 2.).with_rotation(Quat::from_rotation_x(1.4));
        let mut correction = Correction::default();
        assert_pose(correction.apply(first), first);
        correction.reconcile(first, second);
        assert_pose(correction.apply(second), first);
        correction.decay(0.016);
        let visible = correction.apply(second);
        correction.reconcile(second, third);
        assert_pose(correction.apply(third), visible);
        correction.decay(2.);
        assert_pose(correction.apply(third), third);
    }

    #[test]
    fn decay_is_independent_of_render_frame_rate() {
        let before = Transform::from_xyz(3., 0., 5.).with_rotation(Quat::from_rotation_y(2.));
        let after = Transform::IDENTITY;
        let mut coarse = Correction::default();
        let mut fine = Correction::default();
        coarse.reconcile(before, after);
        fine.reconcile(before, after);
        coarse.decay(0.1);
        for _ in 0..20 {
            fine.decay(0.005);
        }
        assert_pose(coarse.apply(after), fine.apply(after));
    }
}
