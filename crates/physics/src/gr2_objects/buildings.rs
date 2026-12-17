//! Independent RR buildings with measured pivots and below-ground foundations.
use super::{Builder, Paint, shapes::ground};

pub(super) fn generate(b: &mut Builder<'_>, source: u8, style: u8, paint: u32) {
    if matches!(source, 70..=72) {
        office(b, source, style, paint);
        return;
    }
    if source == 79 {
        round_office(b, style, paint);
        return;
    }
    if source == 81 {
        round_booth(b, paint);
        return;
    }
    if matches!(source, 74 | 82) {
        house(b, source == 82, paint);
        return;
    }
    let g = ground(b);
    let y = |h: f32| g + (1. - g) * h;
    let trim = Paint::Grey.rgb();
    let glass = 0x01425f70;
    if matches!(source, 77 | 83) {
        stand(b, source == 77 && style == 1, paint);
        return;
    }
    b.cuboid([0.025, 0., 0.025], [0.975, y(0.96), 0.975], paint);
    b.cuboid([0., y(0.96), 0.], [1., 1., 1.], trim);
    // Center the pair horizontally and within the visible wall height.
    let low = y(0.48 - 0.275);
    let high = y(0.48 + 0.275);
    for [a, c] in window_columns(2) {
        for edge in [0.018, 0.977] {
            b.cuboid([edge, low, a], [edge + 0.005, high, c], glass);
            b.cuboid([a, low, edge], [c, high, edge + 0.005], glass);
        }
    }
}

const HOUSE_ROOF: u32 = 0x01272929;
const HOUSE_TRIM: u32 = 0x01d9d7c9;

fn house(builder: &mut Builder<'_>, large: bool, paint: u32) {
    // Work in local metres: the asymmetric envelope includes the porch on -X,
    // not extra width in the rectangular body. Keep the authored placement pivot.
    let bottom = builder.bounds.min[1];
    let ridge = builder.bounds.max[1];
    let b = &mut Builder {
        object: builder.object,
        bounds: super::Bounds {
            min: [0.; 3],
            max: [1.; 3],
        },
        out: &mut *builder.out,
    };
    // Leave room for the end-window sills inside the measured visual envelope.
    let end = if large { 6.98 } else { 4.48 };
    let eave = 4.05;
    let half = if large { 2.2 } else { 1.1 };
    b.cuboid([-2.55, bottom, -end], [2.55, 0.40, end], HOUSE_TRIM);
    b.cuboid([-2.55, 0.40, -end], [2.55, eave - 0.002, end], paint);
    for x in [-2.55, 2.55] {
        let z = if x < 0. { end } else { -end };
        b.quad(
            [x, eave, -z],
            [x, eave, z],
            [0., ridge, z],
            [0., ridge, -z],
            HOUSE_ROOF,
        );
        // Thin fascia hugs the wall, with no projecting roof eaves.
        let inner = x - x.signum() * 0.08;
        // Five millimetres separates the trim from the painted wall plane.
        let outer = x + x.signum() * 0.005;
        b.cuboid(
            [outer.min(inner), eave - 0.10, -end + 0.002],
            [outer.max(inner), eave - 0.004, end - 0.002],
            HOUSE_TRIM,
        );
    }
    for z in [-end, end] {
        let x = if z < 0. { 2.55 } else { -2.55 };
        b.tri([-x, eave, z], [0., ridge, z], [x, eave, z], paint);
        let trim_z = z + z.signum() * 0.005;
        for x in [-2.55, 2.55] {
            b.quad(
                [x, eave, trim_z],
                [0., ridge, trim_z],
                [0., ridge - 0.10, trim_z],
                [x, eave - 0.10, trim_z],
                HOUSE_TRIM,
            );
        }
        let (start, finish) = if z < 0. {
            ([-2.55, z], [2.55, z])
        } else {
            ([2.55, z], [-2.55, z])
        };
        house_window(
            b,
            Facade {
                start,
                end: finish,
                size: [1.; 3],
            },
            [0.5 - 0.65 / 5.1, 0.5 + 0.65 / 5.1],
        );
    }
    for (front, start, finish) in [
        (true, [-2.55, end], [-2.55, -end]),
        (false, [2.55, -end], [2.55, end]),
    ] {
        let facade = Facade {
            start,
            end: finish,
            size: [1.; 3],
        };
        let windows = if front {
            let wing = (end - half) / (2. * end);
            window_columns(if large { 2 } else { 1 })
                .into_iter()
                .flat_map(|[a, c]| [[a * wing, c * wing], [1. - c * wing, 1. - a * wing]])
                .collect()
        } else {
            window_columns(if large { 5 } else { 3 })
        };
        for opening in windows {
            house_window(b, facade, opening);
        }
    }

    let front = if large { -5.0 } else { -4.03 };
    let step_front = if large { -5.4 } else { -4.0554 };
    let porch_eave = if large { 4.05 } else { 3.2 };
    let porch_ridge = if large { 5.15 } else { 4.295 };
    let landing = front + 0.38;
    b.cuboid([landing, bottom, -half], [-2.55, 0.40, half], HOUSE_TRIM);
    for (i, height) in [0.13, 0.26].into_iter().enumerate() {
        b.cuboid(
            [
                step_front + i as f32 * (landing - step_front) / 2.,
                0.,
                -half * 0.55,
            ],
            [landing, height, half * 0.55],
            HOUSE_TRIM,
        );
    }
    // The large house has a deeper, partly enclosed porch; both have an open entry.
    let door_x = if large { -3.75 } else { -2.55 };
    if large {
        b.cuboid([door_x, 0.40, -half], [-2.55, porch_eave, half], paint);
    }
    let entry = Facade {
        start: [door_x, half],
        end: [door_x, -half],
        size: [1.; 3],
    };
    entry.block(
        b,
        [0.5 - 0.52 / (2. * half), 0.5 + 0.52 / (2. * half)],
        [0.40, 2.9],
        [0.01, 0.035],
        Paint::Wood.rgb(),
    );
    for z in [-half, half - 0.14] {
        b.cuboid(
            [landing, 0.40, z],
            [landing + 0.14, porch_eave, z + 0.14],
            HOUSE_TRIM,
        );
        // Low painted side panels, capped in pale trim, leave the stairs open.
        b.cuboid([landing + 0.14, 0.40, z], [door_x, 1.25, z + 0.12], paint);
        b.cuboid([landing, 1.25, z], [door_x, 1.34, z + 0.14], HOUSE_TRIM);
    }
    // Join the porch ridge to the main roof at its actual slope height.
    let join = -2.55 + (porch_ridge - eave) / (ridge - eave) * 2.55;
    for z in [-half, half] {
        let (a, c) = if z < 0. {
            (-2.55, front)
        } else {
            (front, -2.55)
        };
        let (d, e) = if z < 0. { (front, join) } else { (join, front) };
        b.quad(
            [a, porch_eave, z],
            [c, porch_eave, z],
            [d, porch_ridge, 0.],
            [e, porch_ridge, 0.],
            HOUSE_ROOF,
        );
        b.quad(
            [front - 0.005, porch_eave, z],
            [front - 0.005, porch_ridge, 0.],
            [front - 0.005, porch_ridge - 0.10, 0.],
            [front - 0.005, porch_eave - 0.10, z],
            HOUSE_TRIM,
        );
    }
    b.tri(
        [front, porch_eave, -half],
        [front, porch_ridge, 0.],
        [front, porch_eave, half],
        paint,
    );
}

fn house_window(b: &mut Builder<'_>, facade: Facade, opening: [f32; 2]) {
    facade.window(b, opening, [1.45, 2.85], HOUSE_TRIM, true);
    facade.block(b, opening, [2.12, 2.18], [0.015, 0.055], HOUSE_TRIM);
}

// Glass stays opaque and matte; shallow frame geometry supplies depth,
// rather than bright reflection patches or per-window material effects.
const WINDOW_GLASS: u32 = 0x0137464d;
const OFFICE_GLASS: u32 = 0x017895a5;
const OFFICE_MULLION: u32 = 0x01556670;
use super::round::{EAVES, SIDES as ROUND_SIDES, WALL};

fn round_booth(b: &mut Builder<'_>, paint: u32) {
    let g = ground(b);
    let y = |h: f32| g + (1. - g) * h;
    let ring = |i: usize, radius: f32, height: f32| {
        let angle = (i % ROUND_SIDES) as f32 * std::f32::consts::TAU / ROUND_SIDES as f32;
        [
            0.5 + radius * angle.cos(),
            height,
            0.5 + radius * angle.sin(),
        ]
    };
    for side in 0..ROUND_SIDES {
        for (radius, low, high, color) in [
            (WALL, 0., y(EAVES), paint),
            (0.465, y(0.22), y(0.72), 0x01425f70),
            (0.5, y(EAVES), 1., Paint::Grey.rgb()),
        ] {
            b.quad(
                ring(side, radius, low),
                ring(side, radius, high),
                ring(side + 1, radius, high),
                ring(side + 1, radius, low),
                color,
            );
        }
        b.tri(
            [0.5, 0., 0.5],
            ring(side, WALL, 0.),
            ring(side + 1, WALL, 0.),
            paint,
        );
        b.tri(
            [0.5, 1., 0.5],
            ring(side + 1, 0.5, 1.),
            ring(side, 0.5, 1.),
            Paint::Grey.rgb(),
        );
        b.tri(
            [0.5, y(EAVES), 0.5],
            ring(side, 0.5, y(EAVES)),
            ring(side + 1, 0.5, y(EAVES)),
            Paint::Grey.rgb(),
        );
    }
}

/// A facade in unit-box coordinates. Depth and frame widths are in metres,
/// so narrow offices and the two house sizes retain consistent joinery.
#[derive(Clone, Copy)]
struct Facade {
    start: [f32; 2],
    end: [f32; 2],
    size: [f32; 3],
}

impl Facade {
    fn width(self) -> f32 {
        ((self.end[0] - self.start[0]) * self.size[0])
            .hypot((self.end[1] - self.start[1]) * self.size[2])
    }

    fn point(self, u: f32, y: f32, depth: f32) -> [f32; 3] {
        let dx = (self.end[0] - self.start[0]) * self.size[0];
        let dz = (self.end[1] - self.start[1]) * self.size[2];
        let width = self.width();
        [
            self.start[0] + u * (self.end[0] - self.start[0]) + depth * dz / width / self.size[0],
            y,
            self.start[1] + u * (self.end[1] - self.start[1]) - depth * dx / width / self.size[2],
        ]
    }

    fn block(self, b: &mut Builder<'_>, u: [f32; 2], y: [f32; 2], depth: [f32; 2], paint: u32) {
        if u[1] <= u[0] || y[1] <= y[0] {
            return;
        }
        let center = [
            (u[0] + u[1]) * 0.5,
            (y[0] + y[1]) * 0.5,
            (depth[0] + depth[1]) * 0.5,
        ];
        let p = |v: [f32; 3]| b.p(self.point(v[0], v[1], v[2]));
        let origin = p(center);
        let ends = [
            p([u[1], center[1], center[2]]),
            p([center[0], y[1], center[2]]),
            p([center[0], center[1], depth[0]]),
        ];
        b.out.push(crate::scenery_native::Primitive {
            kind: b.object.kind,
            shape: "box".into(),
            color: paint,
            points: std::iter::once(origin)
                .chain(ends.map(|end| std::array::from_fn(|i| end[i] - origin[i])))
                .collect(),
        });
    }

    fn wall(self, b: &mut Builder<'_>, u: [f32; 2], y: [f32; 2], paint: u32) {
        self.block(b, u, y, [-0.22, 0.], paint);
    }

    fn window(self, b: &mut Builder<'_>, u: [f32; 2], y: [f32; 2], frame: u32, divided: bool) {
        let du = 0.075 / self.width();
        let dy = 0.075 / self.size[1];
        // Keep glazing in front of the wall plane, recessed behind its frame.
        // True wall cutouts let a coplanar overlapping building occlude the
        // panes. This shallow assembly also works with morphed office blocks.
        // Pane ends sit inside the frame, avoiding coplanar coloured edge caps.
        self.block(
            b,
            [u[0] + du * 0.5, u[1] - du * 0.5],
            [y[0] + dy * 0.5, y[1] - dy * 0.5],
            [0.012, 0.028],
            WINDOW_GLASS,
        );
        for edge in [[u[0], u[0] + du], [u[1] - du, u[1]]] {
            self.block(b, edge, y, [-0.01, 0.10], frame);
        }
        self.block(
            b,
            [u[0] + du, u[1] - du],
            [y[0], y[0] + dy],
            [-0.01, 0.13],
            frame,
        );
        self.block(
            b,
            [u[0] + du, u[1] - du],
            [y[1] - dy, y[1]],
            [-0.01, 0.10],
            frame,
        );
        if divided {
            let middle = (u[0] + u[1]) * 0.5;
            let half = 0.025 / self.width();
            self.block(
                b,
                [middle - half, middle + half],
                [y[0] + dy, y[1] - dy],
                [0.015, 0.055],
                frame,
            );
        }
    }

    fn glazed(
        self,
        b: &mut Builder<'_>,
        top: f32,
        rows: &[[f32; 2]],
        windows: &[[f32; 2]],
        paint: u32,
        frame: u32,
    ) {
        self.wall(b, [0., 1.], [0., top], paint);
        for &row in rows {
            for &window in windows {
                self.window(b, window, row, frame, windows.len() > 1);
            }
        }
    }

    /// GR1-inspired wraparound glass bands, with thin metal divisions rather
    /// than separate punched windows. The pane remains ahead of the solid
    /// wall plane, preserving coplanar building overlaps.
    fn glass_bands(self, b: &mut Builder<'_>, top: f32, floors: usize, bays: usize, paint: u32) {
        let g = ground(b);
        let bottom = g + (1. - g) * 0.04;
        let pitch = (top - (1. - g) * 0.02 - bottom) / floors as f32;
        let du = 0.04 / self.width();
        let dy = 0.06 / self.size[1];
        self.wall(b, [0., 1.], [0., top], paint);
        for floor in 0..floors {
            let row = [
                bottom + (floor as f32 + 0.11) * pitch,
                bottom + (floor as f32 + 0.89) * pitch,
            ];
            self.block(
                b,
                [du * 0.25, 1. - du * 0.25],
                [row[0] + dy * 0.5, row[1] - dy * 0.5],
                [0.012, 0.028],
                OFFICE_GLASS,
            );
            for edge in [[row[0], row[0] + dy], [row[1] - dy, row[1]]] {
                self.block(b, [0., 1.], edge, [0., 0.07], OFFICE_MULLION);
            }
            for bay in 0..=bays {
                let center = bay as f32 / bays as f32;
                let u = [(center - du * 0.5).max(0.), (center + du * 0.5).min(1.)];
                self.block(b, u, row, [0.015, 0.055], OFFICE_MULLION);
            }
        }
    }
}

/// Center cells first, then size each opening symmetrically within its cell.
fn window_columns(count: usize) -> Vec<[f32; 2]> {
    (0..count)
        .map(|i| {
            let center = 0.05 + (i as f32 + 0.5) * 0.9 / count as f32;
            let half = 0.27 / count as f32;
            [center - half, center + half]
        })
        .collect()
}

fn office(b: &mut Builder<'_>, source: u8, style: u8, paint: u32) {
    let g = ground(b);
    let y = |h: f32| g + (1. - g) * h;
    let floors = match source {
        70 => 6,
        71 => 4,
        _ => 3,
    };
    let rows: Vec<_> = (0..floors)
        .map(|i| {
            let center = 0.08 + (i as f32 + 0.5) * 0.8 / floors as f32;
            [
                y(center - 0.26 / floors as f32),
                y(center + 0.26 / floors as f32),
            ]
        })
        .collect();
    let windows = window_columns(if source == 71 { 2 } else { 4 });
    let corners = [
        [0.025, 0.025],
        [0.975, 0.025],
        [0.975, 0.975],
        [0.025, 0.975],
    ];
    for side in 0..4 {
        let facade = Facade {
            start: corners[side],
            end: corners[(side + 1) % 4],
            size: b.bounds.size(),
        };
        if style == 0 {
            facade.glass_bands(b, y(0.96), floors, if source == 71 { 3 } else { 6 }, paint);
        } else {
            facade.glazed(b, y(0.96), &rows, &windows, paint, 0x01d9d7c9);
        }
    }
    b.cuboid([0.025, 0., 0.025], [0.975, g, 0.975], paint);
    // Keep the original plain roof and envelope for overlapped track scenery.
    b.cuboid([0., y(0.96), 0.], [1., 1., 1.], Paint::Grey.rgb());
}

fn round_office(b: &mut Builder<'_>, style: u8, paint: u32) {
    let g = ground(b);
    let y = |h: f32| g + (1. - g) * h;
    let rows: Vec<_> = (0..6)
        .map(|i| {
            let center = 0.08 + (i as f32 + 0.5) * 0.78 / 6.;
            [y(center - 0.25 / 6.), y(center + 0.25 / 6.)]
        })
        .collect();
    let ring = |i: usize, radius: f32, height: f32| {
        let angle = (i % ROUND_SIDES) as f32 * std::f32::consts::TAU / ROUND_SIDES as f32;
        [
            0.5 + radius * angle.cos(),
            height,
            0.5 + radius * angle.sin(),
        ]
    };
    for side in 0..ROUND_SIDES {
        let a = ring(side, WALL, 0.);
        let c = ring(side + 1, WALL, 0.);
        let facade = Facade {
            start: [a[0], a[2]],
            end: [c[0], c[2]],
            size: b.bounds.size(),
        };
        if style == 0 {
            facade.glass_bands(b, y(EAVES) - 0.002 / b.bounds.size()[1], 6, 1, paint);
        } else {
            facade.glazed(
                b,
                y(EAVES) - 0.002 / b.bounds.size()[1],
                &rows,
                &[[0., 1.]],
                paint,
                0x01d9d7c9,
            );
        }
        b.tri([0.5, 0., 0.5], a, c, paint);
        // The same uninterrupted roof cap, now matching the finer wall outline.
        let a = ring(side, 0.5, y(EAVES));
        let c = ring(side + 1, 0.5, y(EAVES));
        let d = ring(side + 1, 0.5, 1.);
        let e = ring(side, 0.5, 1.);
        let trim = Paint::Grey.rgb();
        b.quad(a, e, d, c, trim);
        b.tri([0.5, y(EAVES), 0.5], a, c, trim);
        b.tri([0.5, 1., 0.5], d, e, trim);
    }
}

fn stand(b: &mut Builder<'_>, covered: bool, paint: u32) {
    let g = ground(b);
    let size = b.bounds.size();
    let small = size[2] < 10.;
    let seat_top = if covered { 0.66 } else { 0.94 };
    let rows = if small { 4 } else { 8 };
    let y = |h: f32| g + (1. - g) * h;
    for row in 0..rows {
        let x = row as f32 / rows as f32;
        let top = y((row + 1) as f32 / rows as f32 * seat_top);
        b.cuboid([x, 0., 0.02], [x + 1. / rows as f32, top, 0.98], 0x018b8d87);
        b.cuboid(
            [x, top, 0.05],
            [x + 0.055, (top + 0.02 * (1. - g)).min(1.), 0.95],
            paint,
        );
    }
    if covered {
        for z in [0., 0.96] {
            b.cuboid([0.92, g, z], [0.96, y(0.95), z + 0.04], Paint::Grey.rgb());
        }
        b.cuboid([0., y(0.95), 0.], [1., 1., 1.], paint);
    } else {
        // Back safety rail reaches the full measured above-ground height.
        b.cuboid([0.96, y(0.93), 0.], [0.998, 1., 1.], Paint::Grey.rgb());
    }
}

pub(super) fn crowd(b: &mut Builder<'_>) {
    let size = b.bounds.size();
    let small = b.object.kind == 211;
    let covered = !small && b.object.style == 1;
    let rows = if small { 4 } else { 8 };
    let seat_top = if covered { 0.66 } else { 0.94 };
    let mut seed = 0x811c9dc5_u32 ^ u32::from(b.object.kind);
    for value in b.object.position {
        seed = (seed ^ value.to_bits()).wrapping_mul(0x01000193);
    }
    let mut rng = crate::scenery_native::VisualRandom::from_seed(seed);
    let random =
        |rng: &mut crate::scenery_native::VisualRandom| (rng.word() >> 8) as f32 / 16777216.;
    for row in 0..rows {
        // Sit at the front of the tread so bent legs hang above the lower row.
        let x = b.bounds.min[0] + row as f32 * size[0] / rows as f32 + 0.25;
        let seat = b.bounds.max[1] * (row + 1) as f32 / rows as f32 * seat_top;
        let mut z = b.bounds.min[2] + 0.7 + random(&mut rng) * 0.4;
        while z < b.bounds.max[2] - 0.7 {
            // GR1's seated figures: a 0.3 m head, 0.6 x 0.8 m torso and
            // broad bent legs. Heads and shirts use palette colours; the lower
            // bodies along the seating fronts are gray.
            for (part, (offset, half)) in [
                ([0., 0.95, 0.], [0.15, 0.15, 0.15]),
                ([0.1, 0.4, 0.], [0.2, 0.4, 0.3]),
                ([-0.1, -0.2, 0.], [0.4, 0.3, 0.5]),
            ]
            .into_iter()
            .enumerate()
            {
                let center = [x + offset[0], seat + offset[1], z];
                let low =
                    std::array::from_fn(|i| (center[i] - half[i] - b.bounds.min[i]) / size[i]);
                let high =
                    std::array::from_fn(|i| (center[i] + half[i] - b.bounds.min[i]) / size[i]);
                // Consume the same visual draws so recolouring lower bodies
                // does not rearrange people or change their heads and shirts.
                let color = 148 + (rng.word() % 11) * 4;
                b.cuboid(low, high, if part == 2 { Paint::Grey.rgb() } else { color });
            }
            z += 0.8 + random(&mut rng) * 0.8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        gr2_objects,
        scenery_native::{Object, Primitive},
    };

    fn model(source: u8, style: u8) -> Vec<Primitive> {
        let mut out = Vec::new();
        gr2_objects::generate(
            &Object {
                kind: 128 + source,
                style,
                position: [0.; 3],
                axis: [0., 0., 1.],
            },
            &mut out,
        )
        .unwrap();
        out
    }

    fn contains(p: &Primitive, point: [f32; 3]) -> bool {
        p.shape == "box"
            && p.points[1..].iter().all(|axis| {
                let projection: f32 = (0..3).map(|i| (point[i] - p.points[0][i]) * axis[i]).sum();
                let squared: f32 = axis.iter().map(|v| v * v).sum();
                projection.abs() < squared - 1e-6
            })
    }

    #[test]
    fn houses_keep_clear_sides_beside_the_front_porch_and_center_end_windows() {
        for source in [74, 82] {
            for style in 0..4 {
                let primitives = model(source, style);
                for z in [-3.5, 3.5] {
                    assert!(!primitives.iter().any(|p| contains(p, [-3.2, 0.8, z])));
                    assert!(primitives.iter().any(|p| contains(p, [-2.5, 0.8, z])));
                }
                let porch_x = if source == 74 { -3.5 } else { -4.5 };
                assert!(primitives.iter().any(|p| contains(p, [porch_x, 0.2, 0.])));
                let ends: Vec<_> = primitives
                    .iter()
                    .filter(|p| p.color == WINDOW_GLASS && p.points[1][0].abs() > 0.1)
                    .collect();
                assert_eq!(ends.len(), 2);
                assert!(ends.iter().all(|p| p.points[0][0].abs() < 1e-5));
                assert!((ends[0].points[0][2] + ends[1].points[0][2]).abs() < 1e-5);
                // Main roof edges meet the body's long walls without overhang.
                for roof in primitives.iter().filter(|p| p.color == HOUSE_ROOF) {
                    assert!(roof.points.iter().all(|p| p[0] <= 2.55));
                }
            }
        }
    }

    #[test]
    fn booth_windows_are_centered_in_visible_walls_and_clear_the_facades() {
        let bounds = gr2_objects::source(73).unwrap().visual_bounds(0);
        let primitives = model(73, 0);
        let panes: Vec<_> = primitives
            .iter()
            .filter(|p| p.color == 0x01425f70)
            .collect();
        assert_eq!(panes.len(), 8);
        for pane in &panes {
            assert!((pane.points[0][1] - 4.9 * 0.48).abs() < 1e-4);
            let normal = if pane.points[1][0].abs() < 0.02 { 0 } else { 2 };
            let horizontal = 2 - normal;
            assert!(
                pane.points[0][normal].abs() - pane.points[normal + 1][normal].abs()
                    > bounds.max[normal] * 0.95
            );
            assert!(panes.iter().any(|other| {
                (other.points[0][horizontal] + pane.points[0][horizontal]).abs() < 1e-4
                    && other.points[0][normal] == pane.points[0][normal]
            }));
        }
    }

    #[test]
    fn round_booth_roof_and_glazing_share_a_fine_circular_outline() {
        let primitives = model(81, 0);
        let panes: Vec<_> = primitives
            .iter()
            .filter(|p| p.color == 0x01425f70)
            .collect();
        assert_eq!(panes.len(), 48);
        let radius = gr2_objects::source(81).unwrap().visual_bounds(0).max[0];
        let mut angles: Vec<_> = primitives
            .iter()
            .flat_map(|p| &p.points)
            .filter(|p| (p[1] - 4.9).abs() < 1e-4 && p[0].hypot(p[2]) > radius * 0.99)
            .map(|p| p[2].atan2(p[0]))
            .collect();
        angles.sort_by(f32::total_cmp);
        angles.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
        assert_eq!(angles.len(), 24);
        assert!(radius * (1. - (std::f32::consts::PI / 24.).cos()) < 0.04);
    }

    #[test]
    fn window_rows_are_centered_and_panes_clear_morphed_wall_planes() {
        for source in [70, 71, 72, 74, 82] {
            let spec = gr2_objects::source(source).unwrap();
            for style in 0..spec.styles.len() as u8 {
                if source <= 72 && style == 0 {
                    continue; // Facade A has continuous glazing instead of separate windows.
                }
                let bounds = spec.visual_bounds(style);
                let size = bounds.size();
                let center = bounds.center();
                let primitives = model(source, style);
                let panes: Vec<_> = primitives
                    .iter()
                    .filter(|p| p.color == WINDOW_GLASS)
                    .collect();
                let house = matches!(source, 74 | 82);
                let (normal_axis, horizontal_axis, wall_fraction) =
                    if house { (0, 2, 0.04) } else { (2, 0, 0.025) };
                let wall = if house {
                    -2.55
                } else {
                    bounds.min[normal_axis] + wall_fraction * size[normal_axis]
                };
                let front: Vec<_> = panes
                    .iter()
                    .filter(|p| (p.points[0][normal_axis] - wall + 0.02).abs() < 1e-4)
                    .collect();
                let expected = match source {
                    70 => 24,
                    71 => 8,
                    72 => 12,
                    74 => 2,
                    _ => 4,
                };
                assert_eq!(front.len(), expected, "source {source}, style {style}");
                for pane in front {
                    let mirrored = 2. * center[horizontal_axis] - pane.points[0][horizontal_axis];
                    assert!(panes.iter().any(|other| {
                        (other.points[0][horizontal_axis] - mirrored).abs() < 1e-4
                            && (other.points[0][1] - pane.points[0][1]).abs() < 1e-4
                            && (other.points[0][normal_axis] - pane.points[0][normal_axis]).abs()
                                < 1e-4
                    }));
                    // Sample a quarter-pane, away from the central mullion.
                    let mut opening =
                        std::array::from_fn(|i| pane.points[0][i] + 0.5 * pane.points[1][i]);
                    opening[1] += 0.5 * pane.points[2][1]; // Clear the house crossbar too.
                    opening[normal_axis] = wall - 0.04;
                    assert!(
                        !primitives.iter().any(|p| contains(p, opening)),
                        "Frame occludes the pane: source {source}, style {style}"
                    );
                    assert!((pane.points[0][normal_axis] - wall + 0.02).abs() < 1e-4);
                    // Sideways-translated buildings share this wall plane.
                    // Their solid piers must remain behind the entire pane.
                    assert!(pane.points[0][normal_axis] + pane.points[3][normal_axis].abs() < wall);
                }
            }
        }
    }

    #[test]
    fn modern_office_glass_wraps_every_face_with_equal_floor_spacing() {
        for (source, floors, sides) in [(70, 6, 4), (71, 4, 4), (72, 3, 4), (79, 6, 24)] {
            let spec = gr2_objects::source(source).unwrap();
            let bounds = spec.visual_bounds(0);
            let primitives = model(source, 0);
            let panes: Vec<_> = primitives
                .iter()
                .filter(|p| p.color == OFFICE_GLASS)
                .collect();
            assert_eq!(panes.len(), floors * sides);
            assert!(!model(source, 1).iter().any(|p| p.color == OFFICE_GLASS));
            let mut levels: Vec<_> = panes.iter().map(|p| p.points[0][1]).collect();
            levels.sort_by(f32::total_cmp);
            levels.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
            assert_eq!(levels.len(), floors);
            let pitch = levels[1] - levels[0];
            for pair in levels.windows(2) {
                assert!((pair[1] - pair[0] - pitch).abs() < 1e-4);
            }
            for pane in panes {
                // The pane ends are recessed 3 cm under each horizontal rail.
                assert!((2. * pane.points[2][1] + 0.06 - 0.78 * pitch).abs() < 1e-4);
                if source != 79 {
                    let width = pane.points[1][0].hypot(pane.points[1][2]) * 2.;
                    // Ten millimetres at either end puts its caps inside the posts.
                    assert!((width + 0.02 - bounds.size()[0] * 0.95).abs() < 1e-4);
                    let center = pane.points[0];
                    let axis = if pane.points[1][0].abs() > 0.1 { 2 } else { 0 };
                    let wall = bounds.size()[axis] * 0.475;
                    assert!(
                        center[axis].abs() > wall,
                        "Glass must clear overlapping wall planes"
                    );
                }
            }
        }
    }

    #[test]
    fn round_roof_has_small_silhouette_steps_and_stays_plain() {
        for style in 0..2 {
            let primitives = model(79, style);
            assert!(primitives.len() <= crate::scenery_native::MAX_OBJECT_PRIMITIVES);
            let mut rim: Vec<_> = primitives
                .iter()
                .filter(|p| p.shape == "triangle")
                .flat_map(|p| &p.points)
                .filter(|p| (p[1] - 20.).abs() < 1e-4 && p[0].hypot(p[2]) > 8.)
                .map(|p| p[2].atan2(p[0]))
                .collect();
            rim.sort_by(f32::total_cmp);
            rim.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
            assert_eq!(rim.len(), 24);
            for i in 0..rim.len() {
                let arc = (rim[(i + 1) % rim.len()] - rim[i]).rem_euclid(std::f32::consts::TAU);
                assert!(8.5 * (1. - (arc * 0.5).cos()) < 0.08);
            }
            assert!(
                primitives
                    .iter()
                    .all(|p| p.shape != "box" || p.points[0][1] < 18.8)
            );
        }
    }
}
