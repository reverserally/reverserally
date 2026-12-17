//! Presentation-only ground shadows: a soft static field under scenery and
//! each car's sharp shadow polygons. Neither participates in terrain
//! revisions, tyre histories, checkpoints, visual RNG or the authoritative world.
use crate::{graphics::ShadowMode, track::Asset};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const SIDE: usize = 1024;
const STATIC_DARKNESS: f32 = 0.48;
/// Car shadow opacity on the ground.
const CAR_DARKNESS: f32 = 0.75;
/// Longest edge, in metres, of the pieces that drape a car shadow over terrain.
const DRAPE_STEP: f32 = 0.75;
/// Most fragments one car's overlapping shadow polygons may split into.
const MAX_PIECES: usize = 160;
/// Sides of the polygon drawn for a wheel's or head's round shadow.
const DISC_SIDES: usize = 16;

// Match the triangles actually drawn by track::terrain_mesh, including saddle
// cells. Bilinear sampling can put a decal below a triangulated hillside.
pub fn terrain_height(track: &Asset, p: Vec2) -> f32 {
    let uv = (p / track.world_size).clamp(Vec2::ZERO, Vec2::ONE) * 63.;
    let cell = uv.floor().min(Vec2::splat(62.));
    let f = uv - cell;
    let i = cell.y as usize * 64 + cell.x as usize;
    let h = |n| track.heights[n] as f32 * 0.05;
    if f.x + f.y <= 1. {
        h(i) + (h(i + 1) - h(i)) * f.x + (h(i + 64) - h(i)) * f.y
    } else {
        h(i + 65) + (h(i + 64) - h(i + 65)) * (1. - f.x) + (h(i + 1) - h(i + 65)) * (1. - f.y)
    }
}

fn barycentric(p: Vec2, face: [Vec3; 3]) -> Option<Vec3> {
    let [a, b, c] = face.map(|p| Vec2::new(p.x, p.z));
    let denominator = (b - a).perp_dot(c - a);
    if denominator.abs() < 1e-8 {
        return None;
    }
    let u = (p - a).perp_dot(c - a) / denominator;
    let v = (b - a).perp_dot(p - a) / denominator;
    (u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001).then_some(Vec3::new(1. - u - v, u, v))
}

fn rasterize(mask: &mut [f32], face: [Vec3; 3], size: f32) {
    let points = face.map(|p| Vec2::new(p.x, p.z) * SIDE as f32 / size);
    let lo = points[0]
        .min(points[1])
        .min(points[2])
        .floor()
        .max(Vec2::ZERO);
    let hi = points[0]
        .max(points[1])
        .max(points[2])
        .ceil()
        .min(Vec2::splat(SIDE as f32));
    for y in lo.y as usize..hi.y.max(0.) as usize {
        for x in lo.x as usize..hi.x.max(0.) as usize {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * size / SIDE as f32;
            if barycentric(p, face).is_some() {
                mask[y * SIDE + x] = 1.;
            }
        }
    }
}

// Separable box blur with zero outside the track. Twice gives a soft triangular
// edge; union coverage caps overlapping forests before and after filtering.
fn blur(mask: &mut Vec<f32>, radius: usize) {
    let diameter = (radius * 2 + 1) as f32;
    for _ in 0..2 {
        for vertical in [false, true] {
            let mut result = vec![0.; mask.len()];
            for row in 0..SIDE {
                let index = |col| {
                    if vertical {
                        col * SIDE + row
                    } else {
                        row * SIDE + col
                    }
                };
                let mut sum = (0..=radius.min(SIDE - 1))
                    .map(|col| mask[index(col)])
                    .sum::<f32>();
                for col in 0..SIDE {
                    result[index(col)] = (sum / diameter).clamp(0., 1.);
                    if col >= radius {
                        sum -= mask[index(col - radius)];
                    }
                    if col + radius + 1 < SIDE {
                        sum += mask[index(col + radius + 1)];
                    }
                }
            }
            *mask = result;
        }
    }
}

pub fn static_texture(track: &Asset, mode: ShadowMode) -> Image {
    let (side, data) = if mode == ShadowMode::Simple {
        let mut canopy = vec![0.; SIDE * SIDE];
        let mut gates = vec![0.; SIDE * SIDE];
        if let Some(scenery) = &track.scenery {
            for (kind, face) in scenery.ground_shadow_faces() {
                match kind {
                    4..=6 | 19..=20 => rasterize(&mut canopy, face, track.world_size),
                    22 => rasterize(&mut gates, face, track.world_size),
                    162 => rasterize(&mut canopy, face, track.world_size),
                    221 => rasterize(&mut gates, face, track.world_size),
                    k if reverserally_engine::gr2_objects::is_tree(k) => {
                        rasterize(&mut canopy, face, track.world_size)
                    }
                    _ => {}
                }
            }
        }
        blur(
            &mut canopy,
            (0.45 * SIDE as f32 / track.world_size)
                .round()
                .clamp(1., 64.) as usize,
        );
        blur(
            &mut gates,
            (0.12 * SIDE as f32 / track.world_size)
                .round()
                .clamp(1., 32.) as usize,
        );
        let data = canopy
            .iter()
            .zip(&gates)
            .enumerate()
            .map(|(i, (&tree, &gate))| {
                let x = (i % SIDE) as f32 + 0.5;
                let z = (i / SIDE) as f32 + 0.5;
                // Only the terrain receives this field; bridge decks and water use
                // their unchanged materials. Exclude the submerged floor as well.
                let dry = f32::from(
                    terrain_height(track, Vec2::new(x, z) * track.world_size / SIDE as f32)
                        >= track.water_level,
                );
                (tree.max(gate).clamp(0., 1.) * STATIC_DARKNESS * dry * 255.).round() as u8
            })
            .collect();
        (SIDE as u32, data)
    } else {
        (1, vec![0])
    };
    let mut image = Image::new(
        Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::R8Unorm,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::linear();
    image
}

#[derive(Resource)]
pub struct CarShadows {
    pub mesh: Handle<Mesh>,
    decks: Vec<Deck>,
    /// Each car's shadow triangles in car space.
    outlines: Vec<Vec<[Vec3; 3]>>,
    /// Each car's wheels and head in car space: centre and radius.
    discs: Vec<Vec<(Vec3, f32)>>,
    last: Vec<(usize, Transform, f32)>,
}

#[derive(Component)]
pub struct Patch;
struct Deck {
    face: [Vec3; 3],
    lo: Vec2,
    hi: Vec2,
}

impl CarShadows {
    /// The receiver's height below `ceiling` at `p`, and whether it is a deck
    /// rather than the terrain.
    pub fn receiver(&self, track: &Asset, p: Vec2, ceiling: f32) -> Option<(f32, bool)> {
        if !track.contains(p.x, p.y) {
            return None;
        }
        let mut height = terrain_height(track, p);
        let mut on_deck = false;
        for deck in &self.decks {
            if p.cmpge(deck.lo).all()
                && p.cmple(deck.hi).all()
                && let Some(weights) = barycentric(p, deck.face)
            {
                let h = weights.dot(Vec3::new(deck.face[0].y, deck.face[1].y, deck.face[2].y));
                if h <= ceiling && h > height {
                    height = h;
                    on_deck = true;
                }
            }
        }
        (height >= track.water_level && height <= ceiling).then_some((height, on_deck))
    }
}

pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    track: &Asset,
    cars: &crate::car::Visual,
) {
    let decks = track
        .scenery
        .as_ref()
        .into_iter()
        .flat_map(|s| s.ground_shadow_faces())
        .filter(|(kind, face)| {
            matches!(kind, 17 | 18 | 30)
                && (face[1] - face[0])
                    .cross(face[2] - face[0])
                    .normalize_or_zero()
                    .y
                    .abs()
                    > 0.15
        })
        .map(|(_, face)| {
            let p = face.map(|p| Vec2::new(p.x, p.z));
            Deck {
                face,
                lo: p[0].min(p[1]).min(p[2]),
                hi: p[0].max(p[1]).max(p[2]),
            }
        })
        .collect();
    let mesh = meshes.add(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.; 3]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.; 4]; 3]),
    );
    commands.spawn((
        Patch,
        Visibility::Visible,
        Mesh3d(mesh.clone()),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            depth_bias: 1.,
            ..default()
        })),
        NotShadowCaster,
        NotShadowReceiver,
        bevy::camera::visibility::NoFrustumCulling,
    ));
    commands.insert_resource(CarShadows {
        mesh,
        decks,
        outlines: cars.0.iter().map(|c| c.shadow_triangles()).collect(),
        discs: cars.0.iter().map(|c| c.shadow_discs()).collect(),
        last: Default::default(),
    });
}

/// How far, in track coordinates, a car shadow point moves per metre above
/// the ground: away from the noon sun, whatever the time of day, so the
/// shadow keeps one shape and place.
fn sun_offset() -> Vec2 {
    let direction = Vec3::from(reverserally_engine::lighting::noon_sun());
    -Vec2::new(direction.x, -direction.z) / direction.y
}

/// A car's shadow seen from above, in track coordinates as (x, 0, y): its
/// shadow triangles and a disc for each wheel and the head. As in GeneRally,
/// each point follows the car's full pose. It then falls away
/// from the noon sun onto `height`, so raised points stretch the shadow past
/// the body and hanging wheels keep their own shadows on a jump.
fn cast_shadow(
    triangles: &[[Vec3; 3]],
    discs: &[(Vec3, f32)],
    pose: &Transform,
    height: f32,
) -> Vec<Vec<Vec3>> {
    let sun = sun_offset();
    let cast = |p: Vec3| {
        let p = pose.transform_point(p);
        let q = Vec2::new(p.x, -p.z) + sun * (p.y - height).max(0.);
        Vec3::new(q.x, 0., q.y)
    };
    let round = discs.iter().map(|&(centre, radius)| {
        let centre = cast(centre);
        (0..DISC_SIDES)
            .map(|i| {
                let angle = std::f32::consts::TAU * i as f32 / DISC_SIDES as f32;
                centre + Vec3::new(angle.cos(), 0., angle.sin()) * radius
            })
            .collect()
    });
    triangles
        .iter()
        .map(|triangle| triangle.map(cast).to_vec())
        .chain(round)
        .collect()
}

/// Opacity of a car's shadow at `clearance` above its receiver.
fn jump_fade(clearance: f32) -> f32 {
    let height = (clearance - 0.35).max(0.);
    // Keep a useful ground-position cue on tall drops (Italy starts roughly
    // 13 metres above its landing). The shadow fades with clearance, but
    // must not become effectively invisible during that jump.
    1. / (1. + height * 0.025)
}

fn signed_area(polygon: &[Vec3]) -> f32 {
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    (1..polygon.len().saturating_sub(1))
        .map(|i| {
            (flat(polygon[i]) - flat(polygon[0])).perp_dot(flat(polygon[i + 1]) - flat(polygon[0]))
        })
        .sum::<f32>()
        * 0.5
}

/// The part of convex `polygon` on one side of the line `a`-`b` seen from
/// above, interpolating every coordinate at the cut.
fn clip(polygon: &[Vec3], a: Vec3, b: Vec3, left: bool) -> Vec<Vec3> {
    let side = |p: Vec3| {
        let d = Vec2::new(b.x - a.x, b.z - a.z).perp_dot(Vec2::new(p.x - a.x, p.z - a.z));
        if left { d } else { -d }
    };
    let mut result = Vec::with_capacity(polygon.len() + 1);
    for (i, &p) in polygon.iter().enumerate() {
        let q = polygon[(i + 1) % polygon.len()];
        let (sp, sq) = (side(p), side(q));
        if sp >= 0. {
            result.push(p);
        }
        if (sp >= 0.) != (sq >= 0.) {
            result.push(p.lerp(q, sp / (sp - sq)));
        }
    }
    result
}

/// Split convex shadow polygons into convex pieces that do not overlap seen
/// from above. Authored shadows may overlap, and wheels and heads overlap the
/// body's; their union darkens once.
fn disjoint(polygons: &[Vec<Vec3>]) -> Vec<Vec<Vec3>> {
    let mut kept: Vec<Vec<Vec3>> = Vec::new();
    let mut pieces = Vec::new();
    for polygon in polygons {
        let area = signed_area(polygon);
        if !area.is_finite() || area.abs() < 1e-6 {
            continue;
        }
        let mut polygon = polygon.clone();
        if area < 0. {
            polygon.reverse();
        }
        let mut fragments = vec![polygon.clone()];
        for other in &kept {
            fragments = fragments
                .into_iter()
                .flat_map(|fragment| {
                    // What lies outside each edge in turn, leaving the overlap.
                    let mut rest = fragment;
                    let mut outside = Vec::new();
                    for e in 0..other.len() {
                        let (a, b) = (other[e], other[(e + 1) % other.len()]);
                        let part = clip(&rest, a, b, false);
                        if signed_area(&part) > 1e-6 {
                            outside.push(part);
                        }
                        rest = clip(&rest, a, b, true);
                        if signed_area(&rest) <= 1e-6 {
                            break;
                        }
                    }
                    outside
                })
                .collect();
        }
        pieces.extend(fragments);
        kept.push(polygon);
        if pieces.len() > MAX_PIECES {
            // Unbounded splitting is not worth it; draw the polygons as given.
            return polygons.to_vec();
        }
    }
    pieces
}

pub fn test_track() -> Asset {
    use reverserally_engine::scenery_native::{self, Object, Terrain};
    let heights: Vec<u8> = (0..4096).map(|i| 32 + (i % 64) as u8 * 2).collect();
    let terrain = Terrain {
        world_size: 64.,
        water_level: 3.,
        heights: heights.clone(),
    };
    let mut objects = vec![];
    for (kind, x, z, angle) in [
        (4, 24., 32., 0.),
        (5, 28., 32., 0.),
        (6, 30., 28., 0.),
        (19, 24., 27., 0.),
        (20, 20., 28., 0.),
        (22, 36., 20., 0.6_f32),
        (17, 46., 42., 0.),
    ] {
        objects.push(Object {
            style: 0,
            kind,
            position: [x, 0., z],
            axis: [angle.cos(), 0., angle.sin()],
        });
    }
    Asset::from_test_view(serde_json::json!({
        "name":"Shadow slope fixture", "world_size":64., "view_angle":60, "view_rotation":0, "original_zoom":105,"camera_height":100,
        "ai_line":[], "water_level":3., "landmap":vec![3;512*512], "heights":heights,
        "land_colors":vec![[110,145,85];16], "runtime_colors":vec![[110,145,85];48],
        "runtime_mark_colors":vec![[110,145,85];48], "water_color":[60,120,160], "starts":[],
        "omitted_objects":{}, "unknown_land_ids":[], "collision_scenery_visible":false,
        "scenery":{"packed_primitives_hex":scenery_native::codec::pack(&scenery_native::generate(&terrain,&objects).unwrap()).unwrap(),
            "palette":vec![[145,165,105];256], "rendered_objects":{}, "approximate_objects":{}, "status":"test"}
    })).unwrap()
}

pub fn update(
    shadows: Option<ResMut<CarShadows>>,
    graphics: Res<crate::graphics::Settings>,
    track: Res<crate::track::View>,
    sim: NonSend<crate::simulation::Simulation>,
    cars: Query<(&crate::render_shared::Car, &Transform, &Visibility)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    if graphics.car_shadow_mode != ShadowMode::Simple {
        return;
    }
    let (Some(mut shadows), Some(track)) = (shadows, &track.asset) else {
        return;
    };
    let patches: Vec<_> = cars
        .iter()
        .filter(|(_, _, visible)| **visible != Visibility::Hidden)
        .map(|(car, pose, _)| {
            let distance = cars
                .iter()
                .filter(|(c, _, _)| !sim.bridge.ai[c.0] && sim.current.controllers[c.0] == 0)
                .map(|(_, p, _)| pose.translation.distance(p.translation))
                .fold(f32::INFINITY, f32::min);
            let fade = crate::render_shared::car_opacity(&sim, car.0, distance);
            (car.0, *pose, fade)
        })
        .collect();
    if patches == shadows.last {
        return;
    }
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    for &(car, pose, fade) in &patches {
        let center = Vec2::new(pose.translation.x, -pose.translation.z);
        let ceiling = pose.translation.y + 0.6;
        let Some((height, _)) = shadows.receiver(track, center, ceiling) else {
            continue;
        };
        let opacity = CAR_DARKNESS * jump_fade(pose.translation.y - height) * fade;
        let sun = sun_offset();
        let cast = cast_shadow(&shadows.outlines[car], &shadows.discs[car], &pose, height);
        // Overlap depends on the projection, so split it here: blending then
        // darkens every covered pixel once.
        let pieces: Vec<Vec<Vec2>> = disjoint(&cast)
            .into_iter()
            .map(|piece| piece.into_iter().map(|p| Vec2::new(p.x, p.z)).collect())
            .collect();
        // The level the shadow lies on, where the car's centre casts.
        let Some((height, on_deck)) = shadows.receiver(
            track,
            center + sun * (pose.translation.y - height).max(0.),
            ceiling,
        ) else {
            continue;
        };
        for piece in &pieces {
            // One subdivision per piece: small wheel and head discs stay a
            // single fan, while long body triangles follow the terrain.
            let longest = (0..piece.len())
                .map(|i| piece[i].distance(piece[(i + 1) % piece.len()]))
                .fold(0., f32::max);
            let n = ((longest / DRAPE_STEP).ceil() as usize).clamp(1, 8);
            for i in 1..piece.len().saturating_sub(1) {
                let [a, b, c] = [piece[0], piece[i], piece[i + 1]];
                let base = positions.len() as u32;
                for row in 0..=n {
                    for column in 0..=n - row {
                        let p = a
                            + (b - a) * (column as f32 / n as f32)
                            + (c - a) * (row as f32 / n as f32);
                        let receiver = shadows.receiver(track, p, ceiling);
                        // Hide vertices on another level of a deck edge, under
                        // water or outside the world rather than draping the
                        // shadow down a cliff. The terrain is continuous, so a
                        // shadow keeps its sharp edge down a steep slope.
                        let level = |(h, deck): (f32, bool)| {
                            (!deck && !on_deck) || (h - height).abs() < 1.2
                        };
                        let alpha = if receiver.is_some_and(level) {
                            opacity
                        } else {
                            0.
                        };
                        positions.push([p.x, receiver.map_or(height, |(h, _)| h) + 0.025, -p.y]);
                        colors.push([0., 0., 0., alpha]);
                    }
                }
                // Row r starts after the previous rows of n + 1, n, ... samples.
                let at = |column: usize, row: usize| {
                    base + (row * (n + 1) - row * row.saturating_sub(1) / 2 + column) as u32
                };
                for row in 0..n {
                    for column in 0..n - row {
                        indices.extend_from_slice(&[
                            at(column, row),
                            at(column + 1, row),
                            at(column, row + 1),
                        ]);
                        if column + 1 < n - row {
                            indices.extend_from_slice(&[
                                at(column + 1, row),
                                at(column + 1, row + 1),
                                at(column, row + 1),
                            ]);
                        }
                    }
                }
            }
        }
    }
    shadows.last = patches;
    // Bevy skips allocating empty vertex buffers but still tries to upload
    // them. Keep a transparent, zero-area triangle when no receiver is valid.
    if positions.is_empty() {
        positions.resize(3, [0.; 3]);
        colors.resize(3, [0.; 4]);
        indices.extend_from_slice(&[0, 1, 2]);
    }
    if let Some(mut mesh) = meshes.get_mut(&shadows.mesh) {
        let normals = vec![[0., 1., 0.]; positions.len()];
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        mesh.insert_indices(Indices::U32(indices));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_field_is_bounded_independent_and_omits_water_and_other_kinds() {
        let mut track = test_track();
        let before = track.heights.clone();
        let cells = track.landmap.clone();
        let data = static_texture(&track, ShadowMode::Simple).data.unwrap();
        assert!(data.iter().any(|v| *v > 0));
        assert!(
            data.iter()
                .all(|v| *v <= (STATIC_DARKNESS * 255.).round() as u8)
        );
        assert!(
            data.as_chunks::<SIDE>()
                .0
                .iter()
                .all(|row| row[..SIDE / 8].iter().all(|v| *v == 0))
        );
        let at = |x: usize, z: usize| data[z * SIDE / 64 * SIDE + x * SIDE / 64];
        assert!(at(24, 32) > 0, "canopy receives a patch");
        assert!(at(36, 20) > 0, "crossbar receives a strip");
        assert_eq!(at(46, 42), 0, "bridge does not cast a static shadow");
        assert_eq!(track.heights, before);
        assert_eq!(track.landmap, cells);
        track.landmap.fill(0); // Tyre/surface revisions cannot change the field.
        assert_eq!(
            static_texture(&track, ShadowMode::Simple).data.unwrap(),
            data
        );
        for mode in [ShadowMode::Off, ShadowMode::Full] {
            assert_eq!(static_texture(&track, mode).data.unwrap(), [0]);
        }
    }
    #[test]
    fn overlaps_use_union_and_edges_clip_without_wrapping() {
        let face = [
            Vec3::new(-1., 0., -1.),
            Vec3::new(3., 0., -1.),
            Vec3::new(-1., 0., 3.),
        ];
        let mut once = vec![0.; SIDE * SIDE];
        rasterize(&mut once, face, 64.);
        let mut repeated = once.clone();
        for _ in 0..100 {
            rasterize(&mut repeated, face, 64.);
        }
        blur(&mut once, 3);
        blur(&mut repeated, 3);
        assert_eq!(once, repeated);
        assert!(once[0] > 0. && once[SIDE - 1] == 0.);
    }
}
