//! Import-time, plan-view corridor fitting. No vehicle or physics world is needed.
use super::{Gr2, Layer, Result, SURFACE_SIDE};
use crate::gr2_objects;

#[derive(Clone)]
enum Shape {
    Box { min: [f32; 2], max: [f32; 2] },
    Circle(f32),
}
#[derive(Clone)]
pub(super) struct Footprint {
    origin: [f32; 2],
    axis: [f32; 2],
    shape: Shape,
}

pub(super) fn footprints(document: &Gr2) -> Vec<Footprint> {
    let mut footprints = Vec::new();
    let gr1 = document.defaults().use_gr1_objects;
    for i in 0..document.count(Layer::Objects) {
        let r = document.record(Layer::Objects, i);
        if gr1 && let Some((kind, offset)) = crate::gr1_objects::counterpart(r.kind, r.style) {
            let angle = (r.values[2] - offset).to_radians();
            let axis = [angle.cos(), -angle.sin()];
            let origin = [r.values[0], r.values[1]];
            let radius = match kind {
                7 | 8 => Some(0.15),
                26 => Some(0.2),
                9 => Some(1.5),
                10 | 24 => Some(0.7),
                32 => Some(0.8),
                _ => None,
            };
            if let Some(radius) = radius {
                footprints.push(Footprint {
                    origin,
                    axis,
                    shape: Shape::Circle(radius),
                });
            } else if matches!(kind, 17 | 18) {
                for solid in crate::gr1_objects::bridge_solids(kind, r.style) {
                    if solid.role == 2 {
                        footprints.push(Footprint {
                            origin,
                            axis,
                            shape: Shape::Box {
                                min: [solid.bounds.min[0], solid.bounds.min[2]],
                                max: [solid.bounds.max[0], solid.bounds.max[2]],
                            },
                        });
                    }
                }
            } else {
                for b in crate::gr1_objects::colliders(kind, r.style) {
                    if b.min[1] <= 0. && b.max[1] > 0. {
                        footprints.push(Footprint {
                            origin,
                            axis,
                            shape: Shape::Box {
                                min: [b.min[0], b.min[2]],
                                max: [b.max[0], b.max[2]],
                            },
                        });
                    }
                }
            }
            continue;
        }
        let (sin, cos) = r.values[2].to_radians().sin_cos();
        let mut add = |shape| {
            footprints.push(Footprint {
                origin: [r.values[0], r.values[1]],
                axis: [sin, cos],
                shape,
            })
        };
        // Original point-contact families retained by the GR2 gameplay reader.
        let radius = match r.kind {
            41 => Some(0.15),     // Concrete post.
            42 => Some(0.2),      // Lamp post.
            43 => Some(1.5),      // Rock.
            44 | 45 => Some(0.7), // Sunk/standing tyre.
            102 => Some(0.8),     // Person (physics::objects::car_person).
            _ => None,
        };
        if let Some(radius) = radius {
            add(Shape::Circle(radius));
        } else if let Some(spec) = gr2_objects::source(r.kind) {
            let mut add_box = |b: gr2_objects::Bounds| {
                add(Shape::Box {
                    min: [b.min[0], b.min[2]],
                    max: [b.max[0], b.max[2]],
                })
            };
            if gr2_objects::crossings::is_crossing(r.kind) {
                for solid in gr2_objects::crossings::solids(r.kind, r.style) {
                    // Decks are driveable, rails bound the roadway, and grounded
                    // supports remain obstacles. Do not fill the crossing's span.
                    if !solid.drive
                        && (solid.role == 2
                            || (solid.bounds.min[1] <= 0. && solid.bounds.max[1] > 0.))
                    {
                        add_box(solid.bounds);
                    }
                }
            } else {
                for &b in spec.styles[r.style as usize].colliders() {
                    // Keep overhead gantry/sign parts out of the ground corridor.
                    if b.min[1] <= 0. && b.max[1] > 0. {
                        add_box(b);
                    }
                }
            }
        } else {
            // Local horizontal envelopes of the remaining legacy contacts in
            // physics/geometry_generated.rs; native +Z is the placement axis.
            let half = match r.kind {
                2 => [0.4, 2.6],       // Pedestrian barrier.
                14 => [0.2, 2.8],      // Fence.
                16 | 17 => [0.8, 1.6], // Hay bale / hedge.
                _ => continue,         // Pit crews are service markers, not static walls.
            };
            add(Shape::Box {
                min: half.map(|v| -v),
                max: half,
            });
        }
    }
    footprints
}

impl Footprint {
    /// World axes of the local X and Z coordinates.
    fn axes(&self) -> [[f32; 2]; 2] {
        [[self.axis[1], -self.axis[0]], self.axis]
    }

    /// World centre and radius of a circle around the footprint.
    pub(super) fn bounds(&self) -> ([f32; 2], f32) {
        match self.shape {
            Shape::Circle(radius) => (self.origin, radius),
            Shape::Box { min, max } => {
                let [ex, ez] = self.axes();
                let c = [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5];
                let centre = std::array::from_fn(|k| self.origin[k] + c[0] * ex[k] + c[1] * ez[k]);
                (centre, (max[0] - min[0]).hypot(max[1] - min[1]) * 0.5)
            }
        }
    }

    /// How far a car body centred at `p`, heading along unit `t` with
    /// `half` width and length, stays clear of the footprint; negative when
    /// they overlap. Boxes use the body's bounding box in their own frame,
    /// the conservative envelope GR2 AI moves its route away from before
    /// checking the body.
    pub(super) fn slack(&self, p: [f32; 2], t: [f32; 2], half: [f32; 2]) -> f32 {
        let n = [t[1], -t[0]];
        let dot = |a: [f32; 2], b: [f32; 2]| a[0] * b[0] + a[1] * b[1];
        match self.shape {
            Shape::Circle(radius) => {
                let d = [self.origin[0] - p[0], self.origin[1] - p[1]];
                let along = (dot(d, t).abs() - half[1]).max(0.);
                let across = (dot(d, n).abs() - half[0]).max(0.);
                along.hypot(across) - radius
            }
            Shape::Box { min, max } => {
                let (centre, _) = self.bounds();
                let d = [centre[0] - p[0], centre[1] - p[1]];
                let [ex, ez] = self.axes();
                let extent = [(max[0] - min[0]) * 0.5, (max[1] - min[1]) * 0.5];
                [ex, ez]
                    .into_iter()
                    .map(|a| {
                        let body = half[1] * dot(t, a).abs() + half[0] * dot(n, a).abs();
                        let object = extent[0] * dot(ex, a).abs() + extent[1] * dot(ez, a).abs();
                        dot(d, a).abs() - body - object
                    })
                    .fold(f32::MIN, f32::max)
            }
        }
    }

    pub(super) fn hit(&self, p: [f32; 2], d: [f32; 2]) -> (Option<f32>, bool) {
        let local = |v: [f32; 2]| {
            [
                v[0] * self.axis[1] - v[1] * self.axis[0],
                v[0] * self.axis[0] + v[1] * self.axis[1],
            ]
        };
        let p = local([p[0] - self.origin[0], p[1] - self.origin[1]]);
        let d = local(d);
        let (enter, exit) = match self.shape {
            Shape::Circle(radius) => {
                let along = p[0] * d[0] + p[1] * d[1];
                let a = d[0] * d[0] + d[1] * d[1];
                let disc = along * along - a * (p[0] * p[0] + p[1] * p[1] - radius * radius);
                if disc < 0. {
                    return (None, false);
                }
                ((-along - disc.sqrt()) / a, (-along + disc.sqrt()) / a)
            }
            Shape::Box { min, max } => {
                let (mut enter, mut exit) = (f32::NEG_INFINITY, f32::INFINITY);
                for axis in 0..2 {
                    if d[axis].abs() < 1e-6 {
                        if p[axis] < min[axis] || p[axis] > max[axis] {
                            return (None, false);
                        }
                    } else {
                        let a = (min[axis] - p[axis]) / d[axis];
                        let b = (max[axis] - p[axis]) / d[axis];
                        enter = enter.max(a.min(b));
                        exit = exit.min(a.max(b));
                    }
                }
                if enter > exit {
                    return (None, false);
                }
                (enter, exit)
            }
        };
        // A center already inside scenery cannot define a safe corridor. Retain
        // its surface-derived extent and report it instead of collapsing it.
        let inside = enter < 0. && exit > 0.;
        ((!inside && exit >= 0.).then_some(enter.max(0.)), inside)
    }
}

/// Traverse every crossed surface cell, returning the exact cell/map edge.
fn surface_edge(document: &Gr2, p: [f32; 2], d: [f32; 2]) -> f32 {
    let scale = SURFACE_SIDE as f64 / f64::from(document.size());
    let p = p.map(|v| f64::from(v) * scale);
    let d = d.map(f64::from);
    let mut cell = p.map(|v| (v.floor() as i32).clamp(0, SURFACE_SIDE as i32 - 1));
    // Tarmac and Tarmac 2 share a corridor, while retaining their authored IDs.
    let material_at = |cell: [i32; 2]| match document.surface(cell[0] as usize, cell[1] as usize) {
        0 | 1 => 0,
        material => material,
    };
    let material = material_at(cell);
    let step = d.map(|v| if v < 0. { -1 } else { 1 });
    let delta = d.map(|v| if v == 0. { f64::INFINITY } else { 1. / v.abs() });
    let mut next: [f64; 2] = std::array::from_fn(|i| {
        if d[i] == 0. {
            f64::INFINITY
        } else {
            ((f64::from(cell[i] + i32::from(step[i] > 0)) - p[i]) / d[i]).max(0.)
        }
    });
    loop {
        let distance = next[0].min(next[1]);
        // Advance both axes at a corner; a zero-length touch is not a new cell.
        for i in 0..2 {
            if next[i] <= distance {
                cell[i] += step[i];
                next[i] += delta[i];
            }
        }
        if cell.iter().any(|&v| v < 0 || v >= SURFACE_SIDE as i32) || material_at(cell) != material
        {
            return (distance / scale) as f32;
        }
    }
}

pub(super) fn place(document: &mut Gr2, notes: &mut Vec<String>) -> Result<()> {
    // Anime import refits after replacing the surface; replace its earlier report.
    notes.retain(|n| !n.starts_with("Boundary review:"));
    let objects = footprints(document);
    let (mut overlaps, mut narrow, mut fallback) = (0, 0, 0);
    for layer in [Layer::Racing, Layer::PitRoute] {
        for i in 0..document.count(layer) {
            let mut r = document.record(layer, i);
            let p = [r.values[0], r.values[1]];
            let (sin, cos) = r.values[2].to_radians().sin_cos();
            let normal = [cos, -sin].map(|v| if v.abs() < 1e-6 { 0. } else { v });
            let mut overlap = false;
            let widths = [-1., 1.].map(|sign| {
                let d = normal.map(|v| v * sign);
                let mut width = surface_edge(document, p, d);
                for object in &objects {
                    let (hit, inside) = object.hit(p, d);
                    overlap |= inside;
                    if let Some(hit) = hit {
                        width = width.min(hit);
                    }
                }
                width
            });
            overlaps += usize::from(overlap);
            narrow += usize::from(widths[0] + widths[1] < 2.);
            if widths[0] + widths[1] > 0. {
                r.values[3] = -widths[0];
                r.values[4] = widths[1];
                document.put_record(layer, i, &r)?;
            } else {
                // GR2 cannot store a zero-width corridor. Keep the conversion's
                // seed width and make the exceptional placement visible.
                fallback += 1;
            }
        }
    }
    if overlaps + narrow + fallback > 0 {
        notes.push(format!("Boundary review: {overlaps} nodes overlap object footprints (containing parts ignored); {narrow} corridors are narrower than 2 units; {fallback} zero-width fits retained their previous offsets. Inspect these routes before racing. Object footprints are projected in 2D; crossings and elevation need manual review."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track_editor::{NewTrack, Record};
    use std::sync::Arc;

    fn road() -> Gr2 {
        let mut doc = Gr2::create(&NewTrack {
            size: 128,
            ..Default::default()
        })
        .unwrap();
        // A road from x=40 to x=60, with an off-center line at x=45.
        for row in Arc::make_mut(&mut doc.sections[7]).chunks_mut(SURFACE_SIDE) {
            row[640..960].fill(0);
        }
        doc
    }
    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 0.0001, "{a} != {b}");
    }
    fn add(doc: &mut Gr2, layer: Layer, kind: u8, values: Vec<f32>) {
        doc.put_record(
            layer,
            doc.count(layer),
            &Record {
                kind,
                style: 0,
                values,
            },
        )
        .unwrap();
    }

    #[test]
    fn body_clearance_pads_corners_of_circles_and_turned_boxes() {
        let circle = Footprint {
            origin: [3., 3.],
            axis: [0., 1.],
            shape: Shape::Circle(0.5),
        };
        // A body of half-width 1 and half-length 2 clears the circle two
        // units off its side, but not one unit off its front corner.
        assert!(circle.slack([0., 3.], [0., 1.], [1., 2.]) >= 0.6);
        assert!(circle.slack([1., 1.], [0., 1.], [1., 2.]) < 0.6);
        // A wall turned 45 degrees: its long axis runs from (-2,-2) to (2,2).
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let wall = Footprint {
            origin: [0., 0.],
            axis: [s, s],
            shape: Shape::Box {
                min: [-0.2, -2.8],
                max: [0.2, 2.8],
            },
        };
        assert!(wall.slack([2.5, 0.], [0., 1.], [1., 2.]) < 0.6);
        assert!(wall.slack([5., 0.], [0., 1.], [1., 2.]) >= 0.6);
        // Parallel to the wall, the body only needs its width and the padding.
        assert!(wall.slack([1.4, -1.4], [s, s], [0.5, 2.]) >= 0.6);
        assert!(wall.slack([0.9, -0.9], [s, s], [0.5, 2.]) < 0.6);
        // Across it, the body's bounding box in the wall's frame counts, even
        // where the turned body itself would pass the wall's end.
        assert!(wall.slack([3.3, 0.], [0., 1.], [0.5, 2.]) < 0.6);
        assert!(wall.slack([4.5, 0.], [0., 1.], [0.5, 2.]) >= 0.6);
    }

    #[test]
    fn surface_scan_finds_asymmetric_edges_reversal_and_map_limits() {
        let doc = road();
        close(surface_edge(&doc, [45., 64.], [-1., 0.]), 5.);
        close(surface_edge(&doc, [45., 64.], [1., 0.]), 15.);
        close(surface_edge(&doc, [45., 64.], [0., 1.]), 64.);
        close(surface_edge(&doc, [45., 0.], [0., -1.]), 0.);
        close(surface_edge(&doc, [45., 128.], [0., -1.]), 128.);
        close(surface_edge(&doc, [45., 128.], [0., 1.]), 0.);
        close(surface_edge(&doc, [45., 64.], [0.6, 0.8]), 25.);
    }

    #[test]
    fn scan_catches_one_pixel_strip_and_surface_at_center_even_on_markings() {
        let mut doc = road();
        for row in Arc::make_mut(&mut doc.sections[7]).chunks_mut(SURFACE_SIDE) {
            row[800] = 9;
        }
        close(surface_edge(&doc, [45., 64.], [1., 0.]), 5.);
        close(surface_edge(&doc, [50.03125, 64.], [1., 0.]), 0.03125);
        close(surface_edge(&doc, [50.03125, 64.], [-1., 0.]), 0.03125);
        // An oblique ray spends less than a fixed step inside this single cell.
        Arc::make_mut(&mut doc.sections[7])[1025 * SURFACE_SIDE + 720] = 9;
        close(
            surface_edge(&doc, [45.01, 64.01], [0.6, 0.8]),
            (64.0625 - 64.01) / 0.8,
        );
    }

    #[test]
    fn mixed_tarmac_fits_outer_edges_for_both_materials_and_routes() {
        let mut doc = road();
        for row in Arc::make_mut(&mut doc.sections[7]).chunks_mut(SURFACE_SIDE) {
            row[720..800].fill(1);
            row[880] = 1;
        }
        let surface = doc.sections[7].clone();
        for (x, left, right) in [(45.5, 5.5, 14.5), (50., 10., 10.)] {
            close(surface_edge(&doc, [x, 64.], [-1., 0.]), left);
            close(surface_edge(&doc, [x, 64.], [1., 0.]), right);
            add(&mut doc, Layer::Racing, 0, vec![x, 64., 0., -1., 1.]);
            add(&mut doc, Layer::PitRoute, 0, vec![x, 64., 180., -1., 1.]);
        }
        place(&mut doc, &mut vec![]).unwrap();
        for (i, (left, right)) in [(5.5, 14.5), (10., 10.)].into_iter().enumerate() {
            let racing = doc.record(Layer::Racing, i);
            close(racing.values[3], -left);
            close(racing.values[4], right);
            let pit = doc.record(Layer::PitRoute, i);
            close(pit.values[3], -right);
            close(pit.values[4], left);
        }
        assert_eq!(doc.sections[7], surface);
    }

    #[test]
    fn fitting_uses_nearest_rotated_object_edge_and_signed_offsets_for_both_routes() {
        let mut doc = road();
        add(&mut doc, Layer::Objects, 10, vec![50., 64., 45.]);
        // A tiny post on the opposite side must not be skipped by sampling.
        add(&mut doc, Layer::Objects, 41, vec![42., 64., 0.]);
        add(&mut doc, Layer::Racing, 0, vec![45., 64., 0., -5., 5.]);
        add(&mut doc, Layer::PitRoute, 0, vec![45., 64., 180., -3., 3.]);
        place(&mut doc, &mut vec![]).unwrap();
        let racing = doc.record(Layer::Racing, 0);
        close(racing.values[3], -2.85);
        close(racing.values[4], 5. - 0.4 * 2f32.sqrt());
        let pit = doc.record(Layer::PitRoute, 0);
        close(pit.values[3], -racing.values[4]);
        close(pit.values[4], -racing.values[3]);
        let reopened = Gr2::decode(&doc.encode().unwrap()).unwrap();
        for layer in [Layer::Racing, Layer::PitRoute] {
            assert_eq!(
                reopened.record(layer, 0).values,
                doc.record(layer, 0).values
            );
        }
    }

    #[test]
    fn surface_precedes_objects_and_overlapping_centers_are_reported() {
        let mut doc = road();
        add(&mut doc, Layer::Objects, 10, vec![70., 64., 0.]);
        add(&mut doc, Layer::Racing, 0, vec![45., 64., 0., -5., 5.]);
        place(&mut doc, &mut vec![]).unwrap();
        assert_eq!(doc.record(Layer::Racing, 0).values[3..], [-5., 15.]);
        add(&mut doc, Layer::Objects, 10, vec![45., 64., 0.]);
        let mut notes = vec![];
        place(&mut doc, &mut notes).unwrap();
        assert_eq!(doc.record(Layer::Racing, 0).values[3..], [-5., 15.]);
        assert!(notes.iter().any(|n| n.contains("1 nodes overlap")));
    }

    #[test]
    fn impossible_corner_fit_retains_editable_offsets_and_reports_once() {
        let mut doc = road();
        // Both perpendicular rays immediately leave the map at this corner.
        add(&mut doc, Layer::Racing, 0, vec![0., 0., 45., -5., 5.]);
        let mut notes = vec![];
        place(&mut doc, &mut notes).unwrap();
        place(&mut doc, &mut notes).unwrap();
        assert_eq!(doc.record(Layer::Racing, 0).values[3..], [-5., 5.]);
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("1 zero-width fits"));
    }

    #[test]
    fn projected_gantry_and_bridge_parts_leave_driveable_openings() {
        let mut doc = road();
        for kind in [93, 91] {
            doc.sections[2] = Arc::new(0u32.to_le_bytes().to_vec());
            let heading = if kind == 93 { 90. } else { 0. };
            add(&mut doc, Layer::Objects, kind, vec![45., 64., heading]);
            let parts = footprints(&doc);
            assert!(!parts.is_empty());
            assert!(parts.iter().all(|p| !p.hit([45., 64.], [1., 0.]).1));
            let edge = parts
                .iter()
                .filter_map(|p| p.hit([45., 64.], [1., 0.]).0)
                .fold(f32::INFINITY, f32::min);
            assert!(edge > 1. && edge < 15., "kind {kind}, edge {edge}");
        }
    }
}
