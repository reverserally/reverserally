//! Validated, direction-independent pit-limit areas in native world coordinates.
use anyhow::{Result, ensure};

pub type Point = [f32; 2];

#[derive(Clone, Debug)]
pub struct Polygon {
    vertices: Vec<Point>,
    bounds: [Point; 2],
}

fn side(a: Point, b: Point, p: Point) -> f64 {
    (f64::from(b[0]) - f64::from(a[0])) * (f64::from(p[1]) - f64::from(a[1]))
        - (f64::from(b[1]) - f64::from(a[1])) * (f64::from(p[0]) - f64::from(a[0]))
}
fn on_segment(a: Point, b: Point, p: Point) -> bool {
    side(a, b, p) == 0. && (0..2).all(|i| p[i] >= a[i].min(b[i]) && p[i] <= a[i].max(b[i]))
}
fn intersects(a: Point, b: Point, c: Point, d: Point) -> bool {
    let opposite = |x: f64, y: f64| (x < 0. && y > 0.) || (x > 0. && y < 0.);
    (opposite(side(a, b, c), side(a, b, d)) && opposite(side(c, d, a), side(c, d, b)))
        || on_segment(a, b, c)
        || on_segment(a, b, d)
        || on_segment(c, d, a)
        || on_segment(c, d, b)
}

impl Polygon {
    pub fn new(vertices: Vec<Point>) -> Result<Self> {
        ensure!(
            (3..=255).contains(&vertices.len()),
            "GR2 limiter polygon needs 3–255 vertices"
        );
        ensure!(
            vertices.iter().flatten().all(|v| v.is_finite()),
            "Nonfinite GR2 limiter polygon"
        );
        let n = vertices.len();
        let mut area = 0.;
        for i in 0..n {
            let a = vertices[i];
            let b = vertices[(i + 1) % n];
            ensure!(a != b, "GR2 limiter polygon has a zero-length edge");
            area += side(vertices[0], a, b);
            // Adjacent edges may share only their common endpoint.
            let c = vertices[(i + 2) % n];
            ensure!(
                !on_segment(a, b, c) && !on_segment(b, c, a),
                "GR2 limiter polygon has overlapping edges"
            );
            for j in i + 2..n {
                if i == 0 && j + 1 == n {
                    continue;
                }
                ensure!(
                    !intersects(a, b, vertices[j], vertices[(j + 1) % n]),
                    "GR2 limiter polygon intersects itself"
                );
            }
        }
        ensure!(area != 0., "GR2 limiter polygon has zero area");
        let bounds = [
            std::array::from_fn(|i| vertices.iter().map(|p| p[i]).fold(f32::INFINITY, f32::min)),
            std::array::from_fn(|i| {
                vertices
                    .iter()
                    .map(|p| p[i])
                    .fold(f32::NEG_INFINITY, f32::max)
            }),
        ];
        Ok(Self { vertices, bounds })
    }
    pub fn vertices(&self) -> &[Point] {
        &self.vertices
    }
    fn edges(&self) -> impl Iterator<Item = (Point, Point)> + '_ {
        self.vertices
            .iter()
            .copied()
            .zip(self.vertices.iter().copied().cycle().skip(1))
    }
    /// Closed boundary, even/odd interior. Both windings and concave areas work.
    pub fn contains(&self, p: Point) -> bool {
        if (0..2).any(|i| p[i] < self.bounds[0][i] || p[i] > self.bounds[1][i]) {
            return false;
        }
        let mut inside = false;
        for (a, b) in self.edges() {
            if on_segment(a, b, p) {
                return true;
            }
            if (a[1] > p[1]) != (b[1] > p[1]) && (side(a, b, p) > 0.) == (b[1] > a[1]) {
                inside = !inside;
            }
        }
        inside
    }
    fn crosses(&self, a: Point, b: Point) -> bool {
        if (0..2).any(|i| a[i].max(b[i]) < self.bounds[0][i] || a[i].min(b[i]) > self.bounds[1][i])
        {
            return false;
        }
        self.edges().any(|(c, d)| intersects(a, b, c, d))
    }
}

/// Areas form a union. A complete outside-to-outside crossing (including an
/// exact edge touch) latches one physics step so thin areas cannot be skipped.
/// An ordinary exit clears immediately; no direction or polygon-index toggle.
pub fn active(polygons: &[Polygon], before: Point, after: Point) -> bool {
    polygons.iter().any(|p| p.contains(after))
        || (!polygons.iter().any(|p| p.contains(before))
            && polygons.iter().any(|p| p.crosses(before, after)))
}

pub fn bytes(polygons: &[Polygon]) -> Vec<u8> {
    let mut out = (polygons.len() as u32).to_le_bytes().to_vec();
    for polygon in polygons {
        out.extend((polygon.vertices.len() as u32).to_le_bytes());
        out.extend(
            polygon
                .vertices
                .iter()
                .flatten()
                .flat_map(|f| f.to_le_bytes()),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn square(x: f32) -> Polygon {
        Polygon::new(vec![[x, 0.], [x + 4., 0.], [x + 4., 4.], [x, 4.]]).unwrap()
    }
    #[test]
    fn pit_limit_concave_edges_winding_union_and_swept_crossings() {
        let vertices = vec![[0., 0.], [4., 0.], [4., 1.], [1., 1.], [1., 4.], [0., 4.]];
        for vertices in [vertices.clone(), vertices.into_iter().rev().collect()] {
            let p = Polygon::new(vertices).unwrap();
            for point in [[0., 0.], [1., 2.], [2., 1.], [0.5, 3.]] {
                assert!(p.contains(point));
            }
            for point in [[2., 2.], [-0.001, 2.], [5., 0.]] {
                assert!(!p.contains(point));
            }
        }
        let areas = [square(0.), square(3.), square(10.)];
        assert!(active(&areas, [2., 2.], [6., 2.])); // Overlap is a union, not a toggle.
        assert!(!active(&areas, [6., 2.], [8., 2.])); // Ordinary exit.
        assert!(active(&areas, [-1., 2.], [15., 2.])); // Entire areas crossed in one step.
        assert!(active(&areas, [15., 2.], [-1., 2.])); // Same in reverse.
        assert!(!active(&areas, [15., 2.], [16., 2.])); // Crossing latch clears.
        assert!(active(&areas, [-1., 0.], [8., 0.])); // Edge is included.
        assert!(!active(&areas, [-1., -0.001], [8., -0.001]));
    }
    #[test]
    fn pit_limit_rejects_degenerate_and_ambiguous_geometry() {
        for vertices in [
            vec![[0., 0.]; 3],
            vec![[0., 0.], [1., 0.], [2., 0.]],
            vec![[0., 0.], [2., 2.], [0., 2.], [2., 0.]],
            vec![[0., 0.], [4., 0.], [2., 0.], [2., 4.]],
            vec![[f32::NAN, 0.], [1., 0.], [1., 1.]],
            vec![[0., 0.]; 256],
        ] {
            assert!(Polygon::new(vertices).is_err());
        }
    }
}
