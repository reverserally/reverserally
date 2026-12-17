//! Load-time foliage reduction. Native recipes and collisions are untouched.
use super::{Primitive, Shape, wind::Leaves};
use bevy::platform::collections::HashSet;
use bevy::prelude::*;

#[derive(Default, serde::Serialize)]
pub(super) struct Stats {
    before: usize,
    duplicate_triangles: usize,
    overlap_candidates: usize,
    buried_triangles: usize,
    after: usize,
}

struct Plant {
    first: usize,
    end: usize,
    low: Vec3,
    high: Vec3,
}

fn plants(source: &[Primitive]) -> Vec<Plant> {
    let mut result = Vec::new();
    let mut i = 0;
    while i < source.len() {
        let p = &source[i];
        let (first, end) = if matches!(p.kind, 4 | 5 | 19 | 20) && matches!(p.shape, Shape::Box) {
            let first = i + 1;
            i = first;
            while i < source.len()
                && source[i].kind == p.kind
                && !matches!(source[i].shape, Shape::Box)
            {
                i += 1;
            }
            (first, i)
        } else if p.kind == 6 && matches!(p.shape, Shape::Triangle) {
            let first = i;
            while i < source.len()
                && source[i].kind == 6
                && matches!(source[i].shape, Shape::Triangle)
            {
                i += 1;
            }
            // The pinned native bush recipe emits 200 exact reverse-winding
            // pairs per placement. An unexpected run stays outside pruning.
            if (i - first).is_multiple_of(400) {
                for first in (first..i).step_by(400) {
                    result.push(plant(source, first, first + 400));
                }
            }
            continue;
        } else {
            i += 1;
            continue;
        };
        if first < end {
            result.push(plant(source, first, end));
        }
    }
    result.extend(gr2_plants(source));
    result
}

fn gr2_leaf(p: &Primitive, kind: u8) -> bool {
    use reverserally_engine::gr2_objects::Paint;
    p.kind == kind
        && matches!(p.shape, Shape::Triangle)
        && p.points.len() == 3
        && (matches!(p.color, 156 | 160)
            || p.color == Paint::White.rgb()
            || p.color == Paint::Pink.rgb())
}

fn gr2_plants(source: &[Primitive]) -> Vec<Plant> {
    let mut result = Vec::new();
    let mut i = 0;
    while i < source.len() {
        let p = &source[i];
        let kind = p.kind;
        if matches!(kind, 158..=161 | 165) && matches!(p.shape, Shape::Box) {
            // Living GR2 trees start with a box trunk, then birch bark boxes,
            // then leaf cards. Stumps/dead branches use tubes, never this header.
            i += 1;
            while i < source.len()
                && source[i].kind == kind
                && matches!(source[i].shape, Shape::Box)
            {
                i += 1;
            }
            let first = i;
            // Broadleaf recipes have exactly 400 cards. In particular, stop
            // before an adjacent white birch stump's white bark triangles.
            let limit = if matches!(kind, 160 | 165) {
                400
            } else {
                usize::MAX
            };
            while i < source.len() && i - first < limit && gr2_leaf(&source[i], kind) {
                i += 1;
            }
            if first < i && (limit == usize::MAX || i - first == limit) {
                result.push(plant(source, first, i));
            }
        } else if kind == 162 && gr2_leaf(p, kind) {
            let first = i;
            while i < source.len() && gr2_leaf(&source[i], kind) {
                i += 1;
            }
            // GR2 bushes retain 200 front cards per placement. Keep individual
            // crowns separate even when consecutive bushes have different styles.
            if (i - first).is_multiple_of(200) {
                for first in (first..i).step_by(200) {
                    result.push(plant(source, first, first + 200));
                }
            }
        } else {
            i += 1;
        }
    }
    result
}

fn plant(source: &[Primitive], first: usize, end: usize) -> Plant {
    let mut low = Vec3::splat(f32::INFINITY);
    let mut high = Vec3::splat(f32::NEG_INFINITY);
    for point in source[first..end].iter().flat_map(|p| &p.points) {
        low = low.min(Vec3::from(*point));
        high = high.max(Vec3::from(*point));
    }
    Plant {
        first,
        end,
        low,
        high,
    }
}

fn foliage(p: &Primitive) -> bool {
    matches!(p.kind, 5 | 6 | 19 | 20) && matches!(p.shape, Shape::Triangle) && p.points.len() == 3
}

/// Return the wind batches in the same order as the surviving primitives.
pub(super) fn apply(source: &mut Vec<Primitive>) -> (Stats, Vec<Option<Leaves>>) {
    let mut stats = Stats {
        before: source.len(),
        ..default()
    };
    let plants = plants(source);
    // GR1 keeps its original eligibility rules; GR2 eligibility comes from
    // recognised canopy runs so similarly coloured bark cannot be pruned.
    let mut leaves: Vec<_> = source.iter().map(foliage).collect();
    for plant in &plants {
        if source[plant.first].kind >= 128 {
            leaves[plant.first..plant.end].fill(true);
        }
    }
    let mut keep = vec![true; source.len()];
    let mut seen = HashSet::new();
    for (i, p) in source.iter().enumerate().filter(|(i, _)| leaves[*i]) {
        let mut points: [[u32; 3]; 3] = std::array::from_fn(|j| p.points[j].map(f32::to_bits));
        points.sort_unstable();
        if !seen.insert((p.kind, p.color, points)) {
            keep[i] = false;
            stats.duplicate_triangles += 1;
        }
    }
    let mut candidates = vec![false; source.len()];
    for (id, plant) in plants.iter().enumerate() {
        // GR1 palms participate in wind but never in overlap reduction.
        if source[plant.first].kind == 4 {
            continue;
        }
        let neighbours: Vec<_> = plants
            .iter()
            .enumerate()
            .filter(|(_, p)| source[p.first].kind != 4)
            .filter(|(other, p)| {
                *other != id && p.low.cmplt(plant.high).all() && p.high.cmpgt(plant.low).all()
            })
            .map(|(_, p)| p)
            .collect();
        for i in plant.first..plant.end {
            if keep[i] && leaves[i] {
                // Bounds are only a broad-phase candidate test. Never
                // replace porous crowns with solid bounding-box blockers.
                candidates[i] = neighbours.iter().any(|p| {
                    source[i].points.iter().all(|v| {
                        let v = Vec3::from(*v);
                        v.cmpgt(p.low + Vec3::splat(0.2)).all()
                            && v.cmplt(p.high - Vec3::splat(0.2)).all()
                    })
                });
            }
        }
    }
    stats.overlap_candidates = candidates.iter().filter(|&&v| v).count();
    let faces: Vec<_> = source
        .iter()
        .enumerate()
        .filter(|(i, _)| keep[*i] && leaves[*i])
        .map(|(i, p)| {
            (
                i,
                std::array::from_fn::<_, 3, _>(|j| Vec3::from(p.points[j])),
            )
        })
        .collect();
    let mut exposed = vec![false; source.len()];
    // Nine two-sided projections cover 18 directions. Protect actual
    // outer leaf layers in each; this is an approximation, not a proof of
    // visibility at every possible camera/light direction. Directions are
    // independent, so they run side by side and combine afterwards.
    let directions = [
        Vec3::X,
        Vec3::Y,
        Vec3::Z,
        Vec3::new(1., 1., 0.),
        Vec3::new(1., -1., 0.),
        Vec3::new(1., 0., 1.),
        Vec3::new(1., 0., -1.),
        Vec3::new(0., 1., 1.),
        Vec3::new(0., 1., -1.),
    ];
    let protected = reverserally_engine::parallel::indexed(directions.len(), |d| {
        project(&faces, &candidates, directions[d].normalize())
    });
    match protected.into_iter().collect::<Option<Vec<_>>>() {
        Some(directions) => {
            for i in directions.into_iter().flatten() {
                exposed[i] = true;
            }
        }
        None => exposed.fill(true), // Bounded work/memory on unusual assets.
    }
    for i in 0..source.len() {
        if keep[i] && candidates[i] && !exposed[i] {
            keep[i] = false;
            stats.buried_triangles += 1;
        }
    }
    // Use the original canopy runs before pruning loses the boundary between
    // snowy birch leaves and white stump bark. Anchor any leaf card reaching
    // the bottom quarter of its own bush, even on tracks with elevation.
    let mut sway = vec![None; source.len()];
    for plant in plants {
        let batch = Leaves::at((plant.low + plant.high) * 0.5);
        let bush = matches!(source[plant.first].kind, 6 | 162);
        let base = plant.low.y + (plant.high.y - plant.low.y) * 0.25;
        for i in plant.first..plant.end {
            let p = &source[i];
            if (leaves[i] || (p.kind == 4 && matches!(p.shape, Shape::Triangle)))
                && (!bush || p.points.iter().all(|v| v[1] > base))
            {
                sway[i] = Some(batch);
            }
        }
    }
    let mut retained = keep.iter();
    source.retain(|_| *retained.next().unwrap());
    let mut retained = keep.into_iter();
    sway.retain(|_| retained.next().unwrap());
    stats.after = source.len();
    (stats, sway)
}

/// Cells a projected triangle may cover, with the bounds `raster` enforces.
enum Footprint {
    Degenerate,
    Oversized,
    Cells { x: [usize; 2], y: [usize; 2] },
}

fn footprint(ps: [Vec3; 3], low: Vec2) -> Footprint {
    let [a, b, c] = ps;
    let ab = (b - a).truncate();
    let ac = (c - a).truncate();
    if (ab.x * ac.y - ab.y * ac.x).abs() < 0.00001 {
        return Footprint::Degenerate;
    }
    let first = a.truncate().min(b.truncate()).min(c.truncate()).floor();
    let last = a.truncate().max(b.truncate()).max(c.truncate()).ceil();
    if (last.x - first.x + 1.) * (last.y - first.y + 1.) > 4096. {
        return Footprint::Oversized;
    }
    let cell = |v: f32, low: f32| (v as i32 - low as i32) as usize;
    Footprint::Cells {
        x: [cell(first.x, low.x), cell(last.x, low.x)],
        y: [cell(first.y, low.y), cell(last.y, low.y)],
    }
}

// Rasterize opaque triangles to protect exposed foliage from overlap pruning.
// Returns the candidates this direction exposes, or None when the scene is
// too large to judge. Only candidates can be pruned, so only depths under a
// candidate are ever read and only candidates need their exposure tested.
fn project(
    faces: &[(usize, [Vec3; 3])],
    candidates: &[bool],
    direction: Vec3,
) -> Option<Vec<usize>> {
    const CELL: f32 = 0.2;
    let right = direction.any_orthonormal_vector();
    let up = direction.cross(right);
    let projected: Vec<_> = faces
        .iter()
        .map(|(i, points)| {
            (
                *i,
                points.map(|p| Vec3::new(p.dot(right) / CELL, p.dot(up) / CELL, p.dot(direction))),
            )
        })
        .collect();
    let mut low = Vec2::splat(f32::INFINITY);
    let mut high = Vec2::splat(f32::NEG_INFINITY);
    for p in projected.iter().flat_map(|(_, ps)| ps) {
        low = low.min(p.truncate());
        high = high.max(p.truncate());
    }
    if !low.is_finite() {
        return Some(Vec::new());
    }
    low = low.floor();
    high = high.ceil();
    let width = (high.x - low.x + 1.) as usize;
    let height = (high.y - low.y + 1.) as usize;
    if width.saturating_mul(height) > 4_000_000 {
        return None;
    }
    // Any oversized face disqualifies the direction, read or not.
    let footprints: Vec<_> = projected
        .iter()
        .map(|(_, ps)| match footprint(*ps, low) {
            Footprint::Oversized => None,
            cells => Some(cells),
        })
        .collect::<Option<_>>()?;
    // Summed cells under candidate bounds answer "may this face cover a
    // read depth?" in constant time.
    let stride = width + 1;
    let mut read = vec![0u32; stride * (height + 1)];
    for ((i, _), cells) in projected.iter().zip(&footprints) {
        if let (true, Footprint::Cells { x, y }) = (candidates[*i], cells) {
            for row in y[0]..=y[1] {
                read[(row + 1) * stride + x[0] + 1..=(row + 1) * stride + x[1] + 1].fill(1);
            }
        }
    }
    for row in 1..=height {
        for column in 1..=width {
            read[row * stride + column] += read[(row - 1) * stride + column]
                + read[row * stride + column - 1]
                - read[(row - 1) * stride + column - 1];
        }
    }
    let covers_read = |x: [usize; 2], y: [usize; 2]| {
        read[(y[1] + 1) * stride + x[1] + 1] + read[y[0] * stride + x[0]]
            != read[y[0] * stride + x[1] + 1] + read[(y[1] + 1) * stride + x[0]]
    };
    let mut depths = vec![[f32::INFINITY, f32::NEG_INFINITY]; width * height];
    for ((_, ps), cells) in projected.iter().zip(&footprints) {
        if let Footprint::Cells { x, y } = cells
            && covers_read(*x, *y)
        {
            raster(*ps, low, width, |pixel, depth| {
                depths[pixel][0] = depths[pixel][0].min(depth);
                depths[pixel][1] = depths[pixel][1].max(depth);
            });
        }
    }
    let mut exposed = Vec::new();
    for (i, ps) in projected.iter().filter(|(i, _)| candidates[*i]) {
        let mut samples = 0;
        let mut visible = false;
        raster(*ps, low, width, |pixel, depth| {
            samples += 1;
            let [near, far] = depths[pixel];
            // Retain a quarter-unit surface layer, not only the frontmost
            // triangle. This protects detail, small gaps and shadow coverage.
            if depth - near < 0.25 || far - depth < 0.25 {
                visible = true;
            }
        });
        let ab = (ps[1] - ps[0]).truncate();
        let ac = (ps[2] - ps[0]).truncate();
        if visible || samples == 0 && (ab.x * ac.y - ab.y * ac.x).abs() >= 0.00001 {
            exposed.push(*i);
        }
    }
    Some(exposed)
}

/// Visit the cells a triangle covers. Callers bound its `footprint` first.
fn raster(ps: [Vec3; 3], low: Vec2, width: usize, mut visit: impl FnMut(usize, f32)) {
    let [a, b, c] = ps;
    let edge = |u: Vec2, v: Vec2| u.x * v.y - u.y * v.x;
    let ab = (b - a).truncate();
    let ac = (c - a).truncate();
    let area = edge(ab, ac);
    if area.abs() < 0.00001 {
        return;
    }
    let first = a.truncate().min(b.truncate()).min(c.truncate()).floor();
    let last = a.truncate().max(b.truncate()).max(c.truncate()).ceil();
    for y in first.y as i32..=last.y as i32 {
        for x in first.x as i32..=last.x as i32 {
            let local = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - a.truncate();
            let u = edge(local, ac) / area;
            let v = edge(ab, local) / area;
            if u >= 0. && v >= 0. && u + v <= 1. {
                let pixel = (y - low.y as i32) as usize * width + (x - low.x as i32) as usize;
                visit(pixel, a.z + u * (b.z - a.z) + v * (c.z - a.z));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduction_is_deterministic_and_preserves_isolated_plants_and_other_scenery() {
        let native = reverserally_engine::scenery_native::generate(
            &reverserally_engine::scenery_native::Terrain {
                world_size: 200.,
                heights: vec![0; 4096],
                water_level: 0.,
            },
            &[6, 5, 19, 20, 8, 9, 21, 23].map(|kind| reverserally_engine::scenery_native::Object {
                style: 0,
                kind,
                position: [kind as f32 * 8., 0., 50.],
                axis: [1., 0., 0.],
            }),
        )
        .unwrap();
        assert_eq!(native.iter().filter(|p| p.kind == 6).count(), 400);
        let source: Vec<_> = native
            .into_iter()
            .map(|p| Primitive {
                kind: p.kind,
                color: p.color,
                shape: if p.shape == "triangle" {
                    Shape::Triangle
                } else {
                    Shape::Box
                },
                points: p.points,
            })
            .collect();
        let snapshot = |ps: &[Primitive]| {
            ps.iter()
                .map(|p| {
                    (
                        p.kind,
                        p.color,
                        std::mem::discriminant(&p.shape),
                        p.points.clone(),
                    )
                })
                .collect::<Vec<_>>()
        };
        let mut overlap = source.clone();
        let (stats, sway) = apply(&mut overlap);
        assert!(overlap.iter().any(|p| p.kind == 23));
        for (p, moving) in overlap.iter().zip(sway) {
            if p.kind != 6 {
                assert_eq!(moving.is_some(), foliage(p), "kind {}", p.kind);
            }
        }
        assert_eq!(stats.buried_triangles, 0);
        assert!(stats.duplicate_triangles >= 200);
        // The native visual RNG also repeats some leaves within these pairs.
        assert!(overlap.iter().filter(|p| p.kind == 6).count() <= 200);
        let unrelated = |ps: &[Primitive]| {
            snapshot(
                &ps.iter()
                    .filter(|p| !foliage(p))
                    .cloned()
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(unrelated(&source), unrelated(&overlap));
        let mut again = source;
        apply(&mut again);
        assert_eq!(snapshot(&again), snapshot(&overlap));
    }
}
