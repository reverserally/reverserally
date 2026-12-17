//! Bounded contacts for RR's simple GR2 scenery. Uses the existing RR response.
use super::{
    collision, cone_generated,
    math::*,
    records::{ObjectRecord, Vehicle},
    world::World,
};
use crate::gr2_objects::{Bounds, get, local, point, vector};

/// Closest point on a solid box, or nearest exit face when embedded.
fn contact(bounds: Bounds, p: V3, radius: f32) -> Option<(V3, V3)> {
    let mut q: V3 = std::array::from_fn(|i| p[i].clamp(bounds.min[i], bounds.max[i]));
    let d = sub(p, q);
    let length = xyz(d, d).sqrt();
    if length >= radius {
        return None;
    }
    if length > 0.00001 {
        return Some((q, divide(d, length)));
    }
    let mut nearest = (f32::INFINITY, 0, 1.);
    for (i, value) in p.iter().enumerate() {
        for (edge, sign) in [(bounds.min[i], -1.), (bounds.max[i], 1.)] {
            let distance = (value - edge).abs();
            if distance < nearest.0 {
                nearest = (distance, i, sign);
            }
        }
    }
    let (_, i, sign) = nearest;
    q[i] = if sign < 0. {
        bounds.min[i]
    } else {
        bounds.max[i]
    };
    let mut normal = [0.; 3];
    normal[i] = sign;
    Some((q, normal))
}

/// One contact for the nearest point of the whole closed surface. Resolving
/// each triangle separately would catch the car on the seams between faces.
fn round_contact(s: &crate::gr2_objects::round::Solid, p: V3, radius: f32) -> Option<(V3, V3)> {
    contact(s.bounds, p, radius)?;
    let mut best = (f32::INFINITY, [0.; 3], [0.; 3]);
    for &[a, b, c] in &s.faces {
        let n = cross(sub(b, a), sub(c, a));
        let n = divide(n, sqrt(xyz(n, n)));
        let projected = sub(p, scale(n, xyz(sub(p, a), n)));
        let mut inside = true;
        for (start, end) in [(a, b), (b, c), (c, a)] {
            let edge = sub(end, start);
            if xyz(cross(edge, sub(projected, start)), n) < 0. {
                inside = false;
                let t = (xyz(sub(p, start), edge) / xyz(edge, edge)).clamp(0., 1.);
                let q = add(start, scale(edge, t));
                let d = sub(p, q);
                let d2 = xyz(d, d);
                if d2 < best.0 {
                    best = (d2, q, n);
                }
            }
        }
        if inside {
            let d = sub(p, projected);
            let d2 = xyz(d, d);
            if d2 < best.0 {
                best = (d2, projected, n);
            }
        }
    }
    let (d2, q, n) = best;
    let d = sub(p, q);
    if xyz(d, n) < 0. || d2 < 1e-10 {
        Some((q, n))
    } else {
        (d2 < radius * radius).then(|| (q, divide(d, sqrt(d2))))
    }
}

enum Surface {
    Box(Bounds),
    Round(&'static crate::gr2_objects::round::Solid),
}
impl Surface {
    fn contact(&self, p: V3, radius: f32) -> Option<(V3, V3)> {
        match self {
            Self::Box(b) => contact(*b, p, radius),
            Self::Round(s) => round_contact(s, p, radius),
        }
    }
}

fn surfaces(spec: &crate::gr2_objects::Spec, style: u8) -> impl Iterator<Item = Surface> {
    let round = crate::gr2_objects::round::solid(spec.source, style);
    let boxes = if round.is_some() {
        &[][..]
    } else {
        spec.styles[style as usize].colliders()
    };
    round
        .into_iter()
        .map(Surface::Round)
        .chain(boxes.iter().copied().map(Surface::Box))
}

/// Additional/reconstructed solids for GR1 geometry styles. Default pairs keep
/// using the original native dispatch, including its scratch and contact order.
pub fn gr1_car(v: &mut Vehicle, w: &mut World, o: &ObjectRecord, scratch: &mut V3) -> bool {
    if o.raw[2] != 1 {
        return false;
    }
    let kind = o.raw[0];
    let style = o.raw[1];
    if !crate::gr1_objects::changes_shape(kind, style) {
        return false;
    }
    if matches!(kind, 17 | 18) {
        crossing_parts(
            v,
            w,
            o,
            if kind == 18 { 91 } else { 90 },
            &crate::gr1_objects::bridge_solids(kind, style),
        );
        return true;
    }
    let roof;
    let parts = if kind == 14 {
        super::geometry_generated::dispatch(v, w, kind, o.vec(4), o.vec(16), scratch);
        roof = crate::gr1_objects::roof();
        roof.as_slice()
    } else {
        crate::gr1_objects::colliders(kind, style)
    };
    for &bounds in parts {
        let p = local(v.state.vec(0x58), o.vec(4), o.vec(16));
        if let Some((q, n)) = contact(bounds, p, v.param(0x18)) {
            collision::plane(
                v,
                w,
                point(q, o.vec(4), o.vec(16)),
                vector(n, o.vec(16)),
                collision::Response {
                    thickness: 0.,
                    friction: 1.,
                    bounce: 0.1,
                    correction: 0.01,
                },
            );
        }
    }
    true
}

pub fn gr1_cone(v: &mut ObjectRecord, o: &ObjectRecord, scratch: &mut V3) -> bool {
    if o.raw[2] != 1 {
        return false;
    }
    let kind = o.raw[0];
    let style = o.raw[1];
    if !crate::gr1_objects::changes_shape(kind, style) {
        return false;
    }
    if matches!(kind, 17 | 18) {
        for s in crate::gr1_objects::bridge_solids(kind, style) {
            let p = local(v.vec(4), o.vec(4), o.vec(16));
            if let Some((q, n)) = prism_contact(s, p, v.get(48)) {
                cone_generated::plane(v, point(q, o.vec(4), o.vec(16)), vector(n, o.vec(16)), 0.);
            }
        }
        return true;
    }
    let roof;
    let parts = if kind == 14 {
        let mut o = o.clone();
        cone_generated::dispatch(v, &mut o, scratch);
        roof = crate::gr1_objects::roof();
        roof.as_slice()
    } else {
        crate::gr1_objects::colliders(kind, style)
    };
    for &bounds in parts {
        let p = local(v.vec(4), o.vec(4), o.vec(16));
        if let Some((q, n)) = contact(bounds, p, v.get(48)) {
            cone_generated::plane(v, point(q, o.vec(4), o.vec(16)), vector(n, o.vec(16)), 0.);
        }
    }
    true
}
pub fn car(v: &mut Vehicle, w: &mut World, o: &ObjectRecord) {
    if o.raw[0] == super::bollards::KIND {
        w.bollard_wheels[w.contact_car] |= super::bollards::contact(v, o);
        return;
    }
    let spec = get(o.raw[0]).expect("GR2 object");
    if spec.source == 44 {
        // Share GR1's rounded contact and upward response, independent of paint.
        super::objects::sunk_tyre(v, w, o, &mut [0.; 3]);
        return;
    }
    if crate::gr2_objects::crossings::is_crossing(spec.source) {
        crossing_car(v, w, o, spec.source);
        return;
    }
    for surface in surfaces(spec, o.raw[1]) {
        let p = local(v.state.vec(0x58), o.vec(4), o.vec(16));
        if let Some((mut q, n)) = surface.contact(p, v.param(0x18)) {
            if xyz(sub(p, q), n) < 0. {
                q = sub(p, scale(n, 0.001));
            }
            let response = collision::Response {
                thickness: 0.,
                friction: 0.8,
                bounce: if spec.source == 11 { 0.05 } else { 0.2 },
                correction: 0.2,
            };
            collision::plane(
                v,
                w,
                point(q, o.vec(4), o.vec(16)),
                vector(n, o.vec(16)),
                response,
            );
        }
    }
}
pub fn cone(v: &mut ObjectRecord, o: &ObjectRecord) {
    let spec = get(o.raw[0]).expect("GR2 object");
    if matches!(spec.source, 46 | 50) {
        return;
    }
    if spec.source == 44 {
        let mut tyre = o.clone();
        tyre.raw[0] = 10;
        cone_generated::dispatch(v, &mut tyre, &mut [0.; 3]);
        return;
    }
    if crate::gr2_objects::crossings::is_crossing(spec.source) {
        for &s in crate::gr2_objects::crossings::solids(spec.source, o.raw[1]) {
            let p = local(v.vec(4), o.vec(4), o.vec(16));
            if let Some((mut q, n)) = prism_contact(s, p, v.get(48)) {
                if xyz(sub(p, q), n) < 0. {
                    q = sub(p, scale(n, 0.001));
                }
                cone_generated::plane(v, point(q, o.vec(4), o.vec(16)), vector(n, o.vec(16)), 0.);
            }
        }
        return;
    }
    for surface in surfaces(spec, o.raw[1]) {
        let p = local(v.vec(4), o.vec(4), o.vec(16));
        if let Some((mut q, n)) = surface.contact(p, v.get(48)) {
            if xyz(sub(p, q), n) < 0. {
                q = sub(p, scale(n, 0.001));
            }
            cone_generated::plane(v, point(q, o.vec(4), o.vec(16)), vector(n, o.vec(16)), 0.);
        }
    }
}

/// Nearest finite convex face, including edges. This never fills an underpass.
fn prism_contact(s: crate::gr2_objects::crossings::Solid, p: V3, radius: f32) -> Option<(V3, V3)> {
    contact(s.bounds, p, radius)?;
    let inside = s.contains(p);
    let mut best = (f32::INFINITY, [0.; 3], [0.; 3]);
    for (face_index, face) in s.faces().into_iter().enumerate() {
        let n = cross(sub(face[1], face[0]), sub(face[2], face[0]));
        let n = divide(n, xyz(n, n).sqrt());
        let projected = sub(p, scale(n, xyz(sub(p, face[0]), n)));
        let mut q = projected;
        if !(0..4).all(|i| {
            xyz(
                cross(sub(face[(i + 1) % 4], face[i]), sub(projected, face[i])),
                n,
            ) >= -1e-5
        }) {
            let mut nearest = (f32::INFINITY, [0.; 3]);
            for i in 0..4 {
                let a = face[i];
                let d = sub(face[(i + 1) % 4], a);
                let t = (xyz(sub(p, a), d) / xyz(d, d)).clamp(0., 1.);
                let candidate = add(a, scale(d, t));
                let delta = sub(p, candidate);
                let distance = xyz(delta, delta);
                if distance < nearest.0 {
                    nearest = (distance, candidate);
                }
            }
            q = nearest.1;
        }
        let d = sub(p, q);
        let distance = xyz(d, d);
        if distance < best.0 {
            best = (
                distance,
                q,
                // A tyre/body approaching the thin buried mouth meets the
                // roadway slope, not a radial lip that acts like a low wall.
                if inside || distance < 1e-10 || s.drive && face_index == 0 && p[1] >= q[1] {
                    n
                } else {
                    divide(d, distance.sqrt())
                },
            );
        }
    }
    (best.0 < radius * radius || inside).then_some((best.1, best.2))
}
fn crossing_car(v: &mut Vehicle, w: &mut World, o: &ObjectRecord, source: u8) {
    crossing_parts(
        v,
        w,
        o,
        source,
        crate::gr2_objects::crossings::solids(source, o.raw[1]),
    );
}
fn crossing_parts(
    v: &mut Vehicle,
    w: &mut World,
    o: &ObjectRecord,
    source: u8,
    parts: &[crate::gr2_objects::crossings::Solid],
) {
    use crate::gr2_objects::crossings::Solid;
    // Flat road bridges have one continuous deck. Treating the visual entrance
    // bevels and internal slab seams as separate body-contact planes creates
    // ramps and repeated impulses on an otherwise level roadway.
    let flat_deck = (source == 91).then(|| {
        let mut deck = *parts
            .iter()
            .find(|s| s.drive && s.bounds.min[2] <= 0. && s.bounds.max[2] >= 0.)
            .expect("Flat bridge central deck");
        deck.bounds.min[2] = -16.;
        deck.bounds.max[2] = 16.;
        deck
    });
    for &s in flat_deck
        .iter()
        .chain(parts.iter().filter(|s| source != 91 || !s.drive))
    {
        let p = local(v.state.vec(0x58), o.vec(4), o.vec(16));
        let body_load = v.state.get(0xb4);
        let mut deck_load = 0.;
        // The bounding sphere reaches through the road into buried crossbeams.
        // Reject a separated body using its actual ellipsoid height, including
        // car tilt and bridge pitch, before resolving any of those edge planes.
        let separated = source == 91 && {
            let up = vector([0., 1., 0.], o.vec(16));
            let radii: V3 = std::array::from_fn(|i| yxz(v.basis(i), up) * v.param(0x10 + i * 4));
            let extent = sqrt(yxz(radii, radii));
            p[1] - extent >= s.bounds.max[1] || p[1] + extent <= s.bounds.min[1]
        };
        let contact = (!separated)
            .then(|| prism_contact(s, p, v.param(0x18)))
            .flatten();
        if let Some((mut q, n)) = contact {
            if xyz(sub(p, q), n) < 0. {
                q = sub(p, scale(n, 0.001));
            }
            let top = [-s.top[1], 1., -s.top[2]];
            let deck_contact = s.drive && xyz(n, top) / xyz(top, top).sqrt() > 0.99;
            let flat_support = source == 91 && deck_contact;
            let hit = collision::plane(
                v,
                w,
                point(q, o.vec(4), o.vec(16)),
                vector(n, o.vec(16)),
                collision::Response {
                    thickness: 0.,
                    friction: 0.8,
                    // Road support uses the terrain response rather than the
                    // stiff scenery impact response used by rails and piers.
                    bounce: if flat_support { 0.3 } else { 0.2 },
                    correction: if flat_support { 0.03 } else { 0.2 },
                },
            );
            if deck_contact {
                deck_load = hit.load;
            }
        }
        // Wheel support is clipped per wheel, not extended across all four wheels
        // or projected up through the underside when travelling beneath a deck.
        if !s.drive || p[1] < Solid::height(s.top, p[0], p[2]) - 0.2 {
            continue;
        }
        let n = vector([-s.top[1], 1., -s.top[2]], o.vec(16));
        if n[1] <= 0.001 {
            continue;
        }
        let origin = point([0., s.top[0], 0.], o.vec(4), o.vec(16));
        let mut supported = [false; 4];
        for (i, supported_wheel) in supported.iter_mut().enumerate() {
            let mut wheel = v.point(i);
            let h =
                origin[1] + ((origin[0] - wheel[0]) * n[0] + (origin[2] - wheel[2]) * n[2]) / n[1];
            let q = local([wheel[0], h, wheel[2]], o.vec(4), o.vec(16));
            if q[0] >= s.bounds.min[0]
                && q[0] <= s.bounds.max[0]
                && q[2] >= s.bounds.min[2]
                && q[2] <= s.bounds.max[2]
                && h > wheel[1]
            {
                wheel[1] = h;
                v.set_point(i, wheel);
                v.state.raw[0xe4 + i] = 2;
                *supported_wheel = true;
            }
        }
        let count = supported.iter().filter(|&&v| v).count();
        if count > 0 && deck_load > 0. {
            // Scenery support must produce tyre grip, not body drag. Distribute
            // the contact load only to wheels actually over this finite deck.
            v.state.set(0xb4, body_load);
            for (i, on) in supported.into_iter().enumerate() {
                if on {
                    v.state.set(
                        0xa4 + 4 * i,
                        v.state.get(0xa4 + 4 * i) + deck_load / count as f32,
                    );
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_walls_leave_corners_clear_and_only_the_roof_overhangs() {
        for (kind, style) in [(79, 0), (79, 1), (81, 0)] {
            let solid = crate::gr2_objects::round::solid(kind, style).unwrap();
            let roof = solid.bounds.max[0];
            let wall = roof * 0.92;
            assert!(round_contact(solid, [wall, 0.5, wall], 0.5).is_none());
            assert!(round_contact(solid, [roof, 0.5, 0.], 0.1).is_none());
            let (q, n) = round_contact(solid, [wall + 0.1, 0.5, 0.], 0.2).unwrap();
            assert!((q[0] - wall).abs() < 0.0001 && n[0] > 0.999);
            let roof_height = solid.bounds.max[1] - 0.1;
            let (q, n) = round_contact(solid, [roof + 0.1, roof_height, 0.], 0.2).unwrap();
            assert!((q[0] - roof).abs() < 0.0001 && n[0] > 0.999);
        }
    }

    #[test]
    fn rocks_and_bales_follow_their_facets_including_the_vertical_profile() {
        for kind in [21, 22, 47, 48, 49, 104] {
            let solid = crate::gr2_objects::round::solid(kind, 0).unwrap();
            let b = solid.bounds;
            assert!(round_contact(solid, b.max, 0.05).is_none(), "{kind}");
            for &[a, b, c] in &solid.faces {
                let center = scale(add(add(a, b), c), 1. / 3.);
                let n = cross(sub(b, a), sub(c, a));
                let n = divide(n, sqrt(xyz(n, n)));
                let p = add(center, scale(n, 0.02));
                let (q, normal) = round_contact(solid, p, 0.03).unwrap();
                assert!(
                    xyz(normal, n) > 0.999 && xyz(sub(q, center), sub(q, center)) < 1e-6,
                    "{kind}"
                );
                assert!(round_contact(solid, p, 0.01).is_none(), "{kind}");
            }
        }
    }

    #[test]
    fn large_house_recesses_are_clear_but_walls_porch_and_steps_are_solid() {
        for style in get(210).unwrap().styles {
            let hit = |p, r| {
                style
                    .colliders()
                    .iter()
                    .any(|&b| contact(b, p, r).is_some())
            };
            for z in [-3.5, 3.5] {
                assert!(
                    !hit([-3.1, 0.8, z], 0.5),
                    "Recess beside porch must be clear"
                );
                assert!(hit([-2.8, 0.8, z], 0.5), "Main wall must remain solid");
            }
            for z in [-2.4, 2.4] {
                assert!(hit([-3.1, 0.8, z], 0.5), "Porch side must stop the car");
            }
            assert!(hit([-4.8, 0.8, 0.], 0.5), "Porch front must remain solid");
            assert!(hit([-5.3, 0.4, 0.], 0.3), "Entry step must remain solid");
            assert!(
                !hit([-5.3, 0.8, 1.8], 0.3),
                "Steps must not fill the porch width"
            );
            assert!(hit([-4.9, 4.2, 0.], 0.2), "Canopy must remain solid");
        }
    }

    #[test]
    fn finite_box_faces_edges_and_inside() {
        let b = Bounds {
            min: [-1., 0., -3.],
            max: [1., 2., 3.],
        };
        assert!(contact(b, [0., 1., 6.], 1.).is_none());
        assert_eq!(
            contact(b, [1.5, 1., 0.], 1.),
            Some(([1., 1., 0.], [1., 0., 0.]))
        );
        let (q, n) = contact(b, [1.4, 1., 3.4], 1.).unwrap();
        assert_eq!(q, [1., 1., 3.]);
        assert!((xyz(n, n) - 1.).abs() < 1e-6);
        assert_eq!(
            contact(b, [0.9, 1., 0.], 1.),
            Some(([1., 1., 0.], [1., 0., 0.]))
        );
    }
    #[test]
    fn gantry_roadway_and_tree_canopy_triggers_are_not_solid() {
        for style in get(221).unwrap().styles {
            assert!(
                style
                    .colliders()
                    .iter()
                    .all(|&b| contact(b, [0., 1., 0.], 1.).is_none())
            );
            let post = style.colliders()[0];
            assert!(contact(post, post.center(), 0.5).is_some());
            let beam = style.colliders()[2];
            assert!(contact(beam, beam.center(), 0.5).is_some());
        }
        for source in [30, 32] {
            let style = &get(128 + source).unwrap().styles[0];
            assert!(
                style
                    .colliders()
                    .iter()
                    .all(|&b| contact(b, [3., 1., 0.], 0.5).is_none())
            );
            assert!(
                style
                    .colliders()
                    .iter()
                    .any(|&b| contact(b, [0., 1., 0.], 0.5).is_some())
            );
        }
        let pole = &get(179).unwrap().styles[0];
        assert!(
            pole.colliders()
                .iter()
                .all(|&b| contact(b, [0., 8., -2.], 0.5).is_none())
        );
    }
}
