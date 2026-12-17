//! Camera-independent ownership of seats shared by overlapping stands.
use super::{Primitive, V3};
use crate::physics::math::{add, cross, divide, scale, sub, xyz};
use std::collections::HashMap;

pub struct Person {
    owner: usize,
    center: V3,
    half: [V3; 3],
    low: V3,
    high: V3,
}

impl Person {
    pub fn new(owner: usize, parts: &[Primitive]) -> Self {
        let origin = parts[0].points[0];
        let axes: [V3; 3] = std::array::from_fn(|i| {
            let a = parts[0].points[i + 1];
            divide(a, xyz(a, a).sqrt())
        });
        let mut low = [f32::INFINITY; 3];
        let mut high = [f32::NEG_INFINITY; 3];
        for part in parts {
            for i in 0..3 {
                let center = xyz(sub(part.points[0], origin), axes[i]);
                let extent: f32 = part.points[1..]
                    .iter()
                    .map(|&a| xyz(a, axes[i]).abs())
                    .sum();
                low[i] = low[i].min(center - extent);
                high[i] = high[i].max(center + extent);
            }
        }
        let mut center = origin;
        let half = std::array::from_fn(|i| {
            center = add(center, scale(axes[i], (low[i] + high[i]) * 0.5));
            // Leave a centimetre between independent crowds. Near-coplanar
            // faces must not compete at float32/GPU depth precision either.
            scale(axes[i], (high[i] - low[i]) * 0.5 + 0.005)
        });
        let extent: V3 = std::array::from_fn(|i| half.iter().map(|a| a[i].abs()).sum());
        Self {
            owner,
            center,
            half,
            low: sub(center, extent),
            high: add(center, extent),
        }
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        let delta = sub(other.center, self.center);
        // Separating axes for oriented boxes, including crossing or pitched stands.
        self.half
            .into_iter()
            .chain(other.half)
            .chain(
                self.half
                    .into_iter()
                    .flat_map(|a| other.half.map(|b| cross(a, b))),
            )
            .all(|axis| {
                let radius: f32 = self
                    .half
                    .iter()
                    .chain(&other.half)
                    .map(|&a| xyz(a, axis).abs())
                    .sum();
                xyz(delta, axis).abs() <= radius + 1e-6
            })
    }

    fn cells(&self) -> impl Iterator<Item = [i32; 3]> {
        let low = self.low.map(|v| (v / 4.).floor() as i32);
        let high = self.high.map(|v| (v / 4.).floor() as i32);
        (low[0]..=high[0]).flat_map(move |x| {
            (low[1]..=high[1]).flat_map(move |y| (low[2]..=high[2]).map(move |z| [x, y, z]))
        })
    }
}

#[derive(Default)]
pub(super) struct Seats {
    people: Vec<Person>,
    cells: HashMap<[i32; 3], Vec<usize>>,
}

impl Seats {
    pub fn insert(&mut self, owner: usize, parts: &[Primitive]) -> bool {
        let person = Person::new(owner, parts);
        if person.cells().any(|cell| {
            self.cells.get(&cell).into_iter().flatten().any(|&id| {
                let previous = &self.people[id];
                previous.owner != owner && person.overlaps(previous)
            })
        }) {
            return false;
        }
        for cell in person.cells() {
            self.cells.entry(cell).or_default().push(self.people.len());
        }
        self.people.push(person);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gr2_objects::{self, Builder, buildings};
    use crate::scenery_native::Object;

    fn stand(kind: u8, style: u8, position: V3, heading: f32) -> Object {
        let (sin, cos) = heading.to_radians().sin_cos();
        Object {
            kind,
            style,
            position,
            axis: [sin, 0., cos],
        }
    }

    fn raw(object: &Object) -> Vec<Primitive> {
        let mut out = Vec::new();
        buildings::crowd(&mut Builder {
            object,
            bounds: gr2_objects::get(object.kind)
                .unwrap()
                .visual_bounds(object.style),
            out: &mut out,
        });
        out
    }

    #[test]
    fn isolated_touching_rotated_and_elevated_crowds_keep_their_original_people() {
        for (kind, style) in [(205, 0), (205, 1), (211, 0)] {
            let a = stand(kind, style, [30., 4., 30.], 27.);
            let length = gr2_objects::get(kind).unwrap().visual_bounds(style).size()[2];
            let touching = add(a.position, gr2_objects::vector([0., 0., length], a.axis));
            for b in [
                stand(kind, style, [60., 4., 30.], 63.),
                stand(kind, style, [30., 24., 30.], 27.),
                stand(kind, style, touching, 27.),
            ] {
                let expected: Vec<_> = raw(&a).into_iter().chain(raw(&b)).collect();
                let mut result = Vec::new();
                gr2_objects::populate_stands(&[a.clone(), b], &mut result).unwrap();
                assert_eq!(result, expected);
            }
        }
    }

    #[test]
    fn duplicate_and_crossing_stands_never_share_people_but_keep_a_stable_owner() {
        for (kind, style) in [(205, 0), (205, 1), (211, 0)] {
            let a = stand(kind, style, [30., 4., 30.], 27.);
            let mut duplicate = Vec::new();
            gr2_objects::populate_stands(&[a.clone(), a.clone()], &mut duplicate).unwrap();
            assert_eq!(duplicate, raw(&a));
            for b in [
                stand(kind, style, [30.01, 4., 30.01], 27.),
                stand(kind, style, [30., 4., 34.], 33.),
            ] {
                let first = raw(&a);
                let second = raw(&b);
                let mut result = Vec::new();
                gr2_objects::populate_stands(&[a.clone(), b.clone()], &mut result).unwrap();
                assert!(result.starts_with(&first));
                assert!(result.len() < first.len() + second.len());
                for person in result[first.len()..].as_chunks::<3>().0 {
                    let later = Person::new(1, person);
                    assert!(
                        first
                            .as_chunks::<3>()
                            .0
                            .iter()
                            .all(|p| !later.overlaps(&Person::new(0, p)))
                    );
                }
                let mut again = Vec::new();
                gr2_objects::populate_stands(&[a.clone(), b], &mut again).unwrap();
                assert_eq!(again, result);
            }
        }
    }
}
