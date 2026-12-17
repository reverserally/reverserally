//! Separate screen bounds for headlight beams and the cars themselves.
//! A bit per car in each column and row gives a 32 x 32 grid in 256 bytes:
//! the columns fill the first eight vectors and the rows the last eight.
use crate::render::{Car, ghosts::Ghost};
use bevy::{camera::primitives::Aabb, prelude::*, render::render_resource::ShaderType};
use reverserally_core::car::ShadowSphere;

pub(super) type Masks = [UVec4; 16];
const CELLS: usize = 32;

// One bit per vehicle, including lap ghosts. The coarse grid keeps the
// full-resolution composite from having to check every rectangle per pixel.
#[derive(Clone, Copy, Default, ShaderType)]
pub(super) struct CarMask {
    cells: Masks,
    rects: [Vec4; 32],
}

type Vehicle = Or<(With<Car>, With<Ghost>)>;
type VisiblePart = (With<Mesh3d>, Without<ShadowSphere>);

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct CarMeshes<'w, 's> {
    roots: Query<'w, 's, &'static Children, Vehicle>,
    parts: Query<
        'w,
        's,
        (
            &'static GlobalTransform,
            &'static Aabb,
            &'static InheritedVisibility,
        ),
        VisiblePart,
    >,
}

impl CarMeshes<'_, '_> {
    pub(super) fn project(&self, clip: Mat4, size: UVec2) -> CarMask {
        let mut mask = CarMask::default();
        // Include the falloff outside the mesh and the 4x4 highlight gather.
        let margin = 6. / size.max(UVec2::ONE).as_vec2();
        let mut index = 0;
        for children in &self.roots {
            let mut rect = Rect::EMPTY;
            for (pose, bounds, visible) in self.parts.iter_many(children.iter()) {
                if visible.get() {
                    rect = rect.union(project_part(clip * pose.to_matrix(), bounds));
                }
            }
            let Rect { min: lo, max: hi } = rect;
            if hi.cmplt(-margin).any() || lo.cmpgt(Vec2::ONE + margin).any() {
                continue;
            }
            mask.rects[index] = vec4(lo.x, lo.y, hi.x, hi.y);
            mark_bounds(&mut mask.cells, 1 << index, lo - margin, hi + margin);
            index += 1;
            if index == mask.rects.len() {
                break;
            }
        }
        mask
    }
}

fn project_part(clip: Mat4, bounds: &Aabb) -> Rect {
    let ends = [bounds.min(), bounds.max()];
    let corners: [Vec4; 8] = std::array::from_fn(|i| {
        clip * vec4(ends[i & 1].x, ends[(i >> 1) & 1].y, ends[i >> 2].z, 1.)
    });
    let uv = |p: Vec4| p.xy() / p.w * vec2(0.5, -0.5) + Vec2::splat(0.5);
    let mut rect = Rect::EMPTY;
    for (i, p) in corners.iter().copied().enumerate() {
        if p.z <= p.w {
            rect = rect.union_point(uv(p));
            continue;
        }
        // Clip the three incident edges to the reverse-Z near plane.
        // A car beside the eye must not suppress flare across the view.
        for axis in [1, 2, 4] {
            let q = corners[i ^ axis];
            if q.z <= q.w {
                let t = (p.z - p.w) / ((p.z - p.w) + (q.w - q.z));
                rect = rect.union_point(uv(p.lerp(q, t)));
            }
        }
    }
    rect
}

pub(super) fn project(clip: Mat4, origins: &[Vec4], directions: &[Vec4]) -> Masks {
    let mut masks = Masks::default();
    for (i, (origin, direction)) in origins.iter().zip(directions).enumerate() {
        let forward = direction.truncate();
        mark(
            &mut masks,
            1 << i,
            clip,
            origin.truncate() + forward * 1.65 + Vec3::Y * 0.28,
            forward,
            [0.67, 0.15, 17., -0.11],
        );
    }
    masks
}

fn mark(
    masks: &mut Masks,
    bit: u32,
    clip: Mat4,
    origin: Vec3,
    axis: Vec3,
    [offset, radius, length, slope]: [f32; 4],
) {
    // All ray samples project to the same pixel. Bound the two expanding
    // cones by their end rectangles. The shader measures height along world
    // Y, so compensate for the pitch of the car's transverse plane.
    let side = Vec3::Y.cross(axis).normalize_or_zero();
    let up = axis.cross(side);
    let mut lo = Vec2::splat(f32::INFINITY);
    let mut hi = Vec2::splat(f32::NEG_INFINITY);
    let mut full = up.y < 0.01;
    for t in [0., length] {
        let r = radius + 0.23 * t;
        for x in [-1., 1.] {
            for y in [-1., 1.] {
                let p = origin
                    + axis * t
                    + side * (x * (offset + r))
                    + up * ((slope * t + y * r) / up.y.max(0.01));
                let q = clip * p.extend(1.);
                // A volume straddling the eye can cover the entire screen.
                if q.w <= 0.0001 || !q.is_finite() {
                    full = true;
                    continue;
                }
                let uv = q.truncate().truncate() * Vec2::new(0.5, -0.5) / q.w + Vec2::splat(0.5);
                lo = lo.min(uv);
                hi = hi.max(uv);
            }
        }
    }
    if full {
        lo = Vec2::ZERO;
        hi = Vec2::ONE;
    }
    mark_bounds(masks, bit, lo, hi);
}

fn mark_bounds(masks: &mut Masks, bit: u32, lo: Vec2, hi: Vec2) {
    for a in 0..2 {
        // Round outwards, including a small guard for projection round-off.
        let min = ((lo[a] - 0.0001) * CELLS as f32).floor() as usize;
        let max = ((hi[a] + 0.0001) * CELLS as f32).ceil() as usize;
        let end = max.min(CELLS);
        for cell in min.min(end)..end {
            let slot = a * CELLS + cell;
            masks[slot / 4][slot % 4] |= bit;
        }
    }
}
