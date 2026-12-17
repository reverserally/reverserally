//! Catalogue-wide depth checks catch exposed coplanar paint, not buried joins.
use super::*;
use reverserally_engine::{gr1_objects, gr2_objects, scenery_native};

struct Face {
    points: [Vec3; 3],
    color: u32,
    closed: bool,
    primitive: usize,
}

/// Whether `other` lies outside the plane of `face`, given both unit normals.
fn off_plane(face: &Face, normal: Vec3, other: &Face, other_normal: Vec3) -> bool {
    normal.dot(other_normal).abs() < 0.99999
        || other
            .points
            .iter()
            .any(|point| normal.dot(*point - face.points[0]).abs() > 2e-5)
}

/// Every value `conflicts` reads from an asset.
fn geometry(asset: &Asset) -> Vec<u32> {
    let primitives = asset.primitives.iter().flat_map(|p| {
        let shape = u32::from(matches!(p.shape, Shape::Box));
        [u32::from(p.kind), p.color, shape, p.points.len() as u32]
            .into_iter()
            .chain(p.points.iter().flatten().map(|v| v.to_bits()))
    });
    primitives
        .chain([u32::MAX])
        .chain(asset.face_masks.iter().map(|&mask| u32::from(mask)))
        .collect()
}

fn conflicts(asset: &Asset) -> std::collections::BTreeSet<(usize, usize)> {
    let mut faces = Vec::new();
    let mut low = Vec3::splat(f32::INFINITY);
    let mut high = Vec3::splat(f32::NEG_INFINITY);
    for (id, p) in asset.primitives.iter().enumerate() {
        for (index, face) in triangles(p).into_iter().enumerate() {
            if asset.face_masks.get(id).copied().unwrap_or(u16::MAX) & (1 << index) == 0 {
                continue;
            }
            for point in face {
                low = low.min(point);
                high = high.max(point);
            }
            faces.push(Face {
                points: face,
                color: p.color,
                closed: closed_solid(p),
                primitive: id,
            });
        }
    }
    let mut result = std::collections::BTreeSet::new();
    if faces.is_empty() {
        return result;
    }
    let normals: Vec<Vec3> = faces
        .iter()
        .map(|face| {
            let [a, b, c] = face.points;
            (b - a).cross(c - a).normalize_or_zero()
        })
        .collect();
    // The second pass reports a face only against a differently coloured face
    // in its plane, so a face without one needs no check at all.
    let partnered: Vec<bool> = faces
        .iter()
        .zip(&normals)
        .map(|(face, &normal)| {
            faces.iter().zip(&normals).any(|(other, &other_normal)| {
                other.color != face.color && !off_plane(face, normal, other, other_normal)
            })
        })
        .collect();
    if !partnered.contains(&true) {
        return result;
    }
    low.y = low.y.max(0.);
    let center = (low + high) * 0.5;
    const SIDE: usize = 96;
    for yaw in 0..8 {
        for elevation in [0.2, 0.7, 1.4] {
            let angle = yaw as f32 * std::f32::consts::FRAC_PI_4 + 0.13;
            let toward = Vec3::new(angle.sin(), elevation, angle.cos()).normalize();
            let right = toward.cross(Vec3::Y).normalize();
            let up = right.cross(toward);
            let project = |p: Vec3| {
                Vec3::new(
                    (p - center).dot(right),
                    (p - center).dot(up),
                    (p - center).dot(toward),
                )
            };
            let mut min = Vec2::splat(f32::INFINITY);
            let mut max = Vec2::splat(f32::NEG_INFINITY);
            for face in &faces {
                for &point in &face.points {
                    // Ignore buried foundations when fitting real viewing directions.
                    let p = project(Vec3::new(point.x, point.y.max(0.), point.z));
                    min = min.min(p.truncate());
                    max = max.max(p.truncate());
                }
            }
            let scale = (SIDE as f32 - 2.) / (max - min).max_element();
            let mut pixels = vec![(f32::NEG_INFINITY, usize::MAX); SIDE * SIDE];
            for (id, face) in faces.iter().enumerate() {
                let n = (face.points[1] - face.points[0]).cross(face.points[2] - face.points[0]);
                if face.closed && n.dot(toward) <= 0. {
                    continue;
                }
                let p = face.points.map(|p| {
                    let q = project(p);
                    let xy = (q.truncate() - min) * scale + Vec2::ONE;
                    Vec3::new(xy.x, xy.y, q.z)
                });
                let [a, b, c] = p.map(Vec3::truncate);
                let area = (b - a).perp_dot(c - a);
                if area.abs() < 1e-6 {
                    continue;
                }
                let lo = a.min(b).min(c).floor().max(Vec2::ZERO).as_uvec2();
                let hi = a
                    .max(b)
                    .max(c)
                    .ceil()
                    .clamp(Vec2::ZERO, Vec2::splat((SIDE - 1) as f32))
                    .as_uvec2();
                for y in lo.y..=hi.y {
                    for x in lo.x..=hi.x {
                        let q = Vec2::new(x as f32 + 0.37, y as f32 + 0.61);
                        let weights = [
                            (b - q).perp_dot(c - q) / area,
                            (c - q).perp_dot(a - q) / area,
                            (a - q).perp_dot(b - q) / area,
                        ];
                        if weights.iter().any(|&w| w < 1e-4) {
                            continue;
                        }
                        if weights
                            .iter()
                            .zip(face.points)
                            .map(|(w, p)| w * p.y)
                            .sum::<f32>()
                            < -0.055
                        {
                            continue;
                        }
                        let depth = weights.iter().zip(p).map(|(w, p)| w * p.z).sum::<f32>();
                        let pixel = &mut pixels[y as usize * SIDE + x as usize];
                        if depth > pixel.0 {
                            *pixel = (depth, id);
                        }
                    }
                }
            }
            // A second pass checks only the final visible layer, so later solids
            // can hide internal caps and intersecting support faces.
            for (id, face) in faces.iter().enumerate() {
                if !partnered[id] {
                    continue;
                }
                let n = (face.points[1] - face.points[0]).cross(face.points[2] - face.points[0]);
                if face.closed && n.dot(toward) <= 0. {
                    continue;
                }
                let p = face.points.map(|p| {
                    let q = project(p);
                    let xy = (q.truncate() - min) * scale + Vec2::ONE;
                    Vec3::new(xy.x, xy.y, q.z)
                });
                let [a, b, c] = p.map(Vec3::truncate);
                let area = (b - a).perp_dot(c - a);
                if area.abs() < 1e-6 {
                    continue;
                }
                let lo = a.min(b).min(c).floor().max(Vec2::ZERO).as_uvec2();
                let hi = a
                    .max(b)
                    .max(c)
                    .ceil()
                    .clamp(Vec2::ZERO, Vec2::splat((SIDE - 1) as f32))
                    .as_uvec2();
                for y in lo.y..=hi.y {
                    for x in lo.x..=hi.x {
                        let q = Vec2::new(x as f32 + 0.37, y as f32 + 0.61);
                        let w = [
                            (b - q).perp_dot(c - q) / area,
                            (c - q).perp_dot(a - q) / area,
                            (a - q).perp_dot(b - q) / area,
                        ];
                        if w.iter().any(|&w| w < 1e-4) {
                            continue;
                        }
                        if w.iter().zip(face.points).map(|(w, p)| w * p.y).sum::<f32>() < -0.055 {
                            continue;
                        }
                        let depth = w.iter().zip(p).map(|(w, p)| w * p.z).sum::<f32>();
                        let (front, other) = pixels[y as usize * SIDE + x as usize];
                        if other == usize::MAX || other == id || faces[other].color == face.color {
                            continue;
                        }
                        if off_plane(face, normals[id], &faces[other], normals[other]) {
                            continue;
                        }
                        if (depth - front).abs() < 2e-5 {
                            result.insert((
                                face.primitive.min(faces[other].primitive),
                                face.primitive.max(faces[other].primitive),
                            ));
                        }
                    }
                }
            }
        }
    }
    result
}

#[test]
fn catalogue_has_no_exposed_competing_surfaces() {
    let terrain = scenery_native::Terrain {
        world_size: 200.,
        heights: vec![0; 4096],
        water_level: 0.,
    };
    let mut errors = Vec::new();
    let gr1 = (1..=36).filter_map(|kind| {
        gr1_objects::source(kind)
            .and_then(gr2_objects::source)
            .map(|s| (kind, s))
    });
    let gr2 = gr2_objects::SPECS.iter().map(|s| (s.kind(), s));
    for (kind, spec) in gr1.chain(gr2) {
        for style in 0..spec.styles.len() as u8 {
            let source = scenery_native::generate(
                &terrain,
                &[scenery_native::Object {
                    kind,
                    style,
                    position: [100., 0., 100.],
                    axis: [0., 0., 1.],
                }],
            )
            .unwrap();
            let mut asset = gallery_asset(source, &[[128; 3]; 256]);
            let gallery = geometry(&asset);
            let gallery_hits = conflicts(&asset);
            if !gallery_hits.is_empty() {
                errors.push(format!(
                    "gallery kind {kind} {} style {style}: {:?}",
                    spec.name,
                    gallery_hits.iter().take(8).collect::<Vec<_>>()
                ));
            }
            asset.prepare(crate::graphics::Settings::from_options(
                crate::graphics::TerrainFilter::Classic,
                false,
                crate::graphics::ShadowMode::Off,
                crate::graphics::Antialiasing::Off,
                2048,
                1,
            ));
            // Preparation only varies and reduces trees and foliage; other
            // objects reach the race as the gallery shows them.
            if geometry(&asset) == gallery {
                continue;
            }
            let hits = conflicts(&asset);
            if !hits.is_empty() {
                errors.push(format!(
                    "kind {kind} {} style {style}: {:?}",
                    spec.name,
                    hits.iter().take(8).collect::<Vec<_>>()
                ));
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
