use super::{Primitive, Shape};
use bevy::prelude::*;
fn reflect(p: Vec3) -> Vec3 {
    Vec3::new(p.x, p.y, -p.z)
}

pub fn side_rail(p: &Primitive) -> Option<[Vec3; 4]> {
    if p.kind != 14 || p.color != 180 || !matches!(p.shape, Shape::Box) {
        return None;
    }
    let [center, across, up, along] = p.points[..] else {
        return None;
    };
    let rail = [center, across, up, along].map(Vec3::from);
    (rail[1].length() < 0.3 && rail[2].length() < 0.6 && rail[3].length() > 4.).then_some(rail)
}

#[derive(Default)]
pub struct Baker {
    first_rail: Option<Vec3>,
    sources: Option<[Vec3; 2]>,
}

impl Baker {
    pub fn observe(&mut self, p: &Primitive) {
        if p.kind != 14 {
            *self = Self::default();
            return;
        }
        // The native stand starts with two sloping side rails. Their authored
        // basis follows rotated/elevated stands; neither palette RGB nor world
        // origin is used to guess placement. Other rails and spectators differ
        // in size. Reduction retains source order and masks only buried faces.
        if let Some([center, _, _, along]) = side_rail(p) {
            let source = reflect(center + along * 0.35 + Vec3::Y * 7.);
            if let Some(first) = self.first_rail.take() {
                self.sources = Some([first, source]);
            } else {
                self.sources = None;
                self.first_rail = Some(source);
            }
        }
    }

    pub fn irradiance(&self, p: &Primitive, point: Vec3, normal: Vec3) -> f32 {
        // Only seating and spectators receive fill. Retain dark structural rails,
        // backs and undersides, instead of making the entire stand self-luminous.
        let crowd = p.points[1..].iter().all(|a| Vec3::from(*a).length() < 1.);
        if p.kind != 14 || !(p.color == 144 || crowd) {
            return 0.;
        }
        let Some(sources) = self.sources else {
            return 0.;
        };
        sources
            .into_iter()
            .map(|source| {
                let delta = source - point;
                normal.dot(delta.normalize_or_zero()).max(0.) / (1. + delta.length_squared() / 180.)
            })
            .sum::<f32>()
            * 0.5
    }
}
