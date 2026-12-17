//! Geometry shared by the game, gallery and editor preview.
use crate::terrain_data::{height_sample, height_scale, height_side};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, MeshVertexAttribute, VertexFormat},
    prelude::*,
    render::render_resource::PrimitiveTopology,
};

pub fn terrain_mesh(world_size: f32, heights: &[u8]) -> Mesh {
    let side = height_side(heights);
    let mut positions = Vec::with_capacity(side * side);
    let mut uv = Vec::with_capacity(side * side);
    let mut indices = Vec::with_capacity((side - 1) * (side - 1) * 6);
    for z in 0..side {
        for x in 0..side {
            let u = x as f32 / (side - 1) as f32;
            let v = z as f32 / (side - 1) as f32;
            positions.push([
                u * world_size,
                height_sample(heights, z * side + x) * height_scale(heights),
                -v * world_size,
            ]);
            uv.push([u, v]);
            if x < side - 1 && z < side - 1 {
                let i = (z * side + x) as u32;
                let stride = side as u32;
                indices.extend_from_slice(&[
                    i,
                    i + 1,
                    i + stride,
                    i + 1,
                    i + stride + 1,
                    i + stride,
                ]);
            }
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(indices));
    mesh.compute_smooth_normals();
    mesh
}

pub fn triangles(points: &[[f32; 3]], is_box: bool) -> Vec<[Vec3; 3]> {
    let p: Vec<Vec3> = points.iter().copied().map(Vec3::from).collect();
    match is_box {
        false => vec![[p[0], p[1], p[2]]],
        true => {
            // GR1 takes center and three half-axis vectors. They
            // may be tilted by terrain; retaining the vectors also retains shear.
            let mut result = Vec::with_capacity(12);
            for (axis, u, v) in [(1, 2, 3), (2, 3, 1), (3, 1, 2)] {
                for sign in [-1., 1.] {
                    let center = p[0] + p[axis] * sign;
                    let a = center - p[u] - p[v];
                    let b = center + p[u] - p[v];
                    let c = center + p[u] + p[v];
                    let d = center - p[u] + p[v];
                    let mut faces = [[a, b, c], [a, c, d]];
                    for face in &mut faces {
                        if (face[1] - face[0])
                            .cross(face[2] - face[0])
                            .dot(center - p[0])
                            < 0.
                        {
                            face.swap(1, 2);
                        }
                    }
                    result.extend(faces);
                }
            }
            result
        }
    }
}

/// Presentation geometry keeps the frozen GR1 recipes intact. The original sign
/// stores its front, inset and reverse-wound back on one plane, ahead of the
/// post on local +Z. Its front winding points toward the post; layer the front
/// outward, and the back toward the post, independently of that winding.
pub fn scenery_triangles(primitive: &crate::visual_lighting::Primitive) -> Vec<[Vec3; 3]> {
    use crate::visual_lighting::Shape;
    // These legacy trim/foundation boxes share exterior planes with their
    // neighbouring panels. Expand their half axes by 2 mm in presentation only,
    // keeping closed corners and the original source/collision geometry.
    let crowd_legs = primitive.kind == 14
        && matches!(primitive.shape, Shape::Box)
        && Vec3::from(primitive.points[1]).length() > 0.4
        && Vec3::from(primitive.points[1]).length() < 0.6
        && Vec3::from(primitive.points[3]).length() < 0.41;
    let clearance = if crowd_legs {
        // Legacy seated figures overlap at their knees and backs. Give each
        // clothing colour its own bounded clearance, preserving every figure
        // and its paint without competing coplanar surfaces between neighbours.
        0.0005 * (1. + (primitive.color.saturating_sub(144) / 4).min(11) as f32)
    } else {
        match (primitive.kind, primitive.color) {
            (11 | 12 | 14, 144) => 0.002,
            _ => 0.,
        }
    };
    let mut corrected;
    let points = if matches!(primitive.shape, Shape::Box) && clearance > 0. {
        corrected = primitive.points.clone();
        for axis in &mut corrected[1..] {
            let v = Vec3::from(*axis);
            if v.length_squared() > 0. {
                *axis = (v + v.normalize() * clearance).to_array();
            }
        }
        &corrected
    } else {
        &primitive.points
    };
    let mut faces = triangles(points, matches!(primitive.shape, Shape::Box));
    if primitive.kind == 17 && matches!(primitive.shape, Shape::Triangle) {
        // Deck triangles share their underside plane with the side rails.
        for face in &mut faces {
            let normal = (face[1] - face[0])
                .cross(face[2] - face[0])
                .normalize_or_zero();
            for point in face {
                *point += normal * 0.002;
            }
        }
    }
    if primitive.kind == 7 && matches!(primitive.shape, Shape::Triangle) {
        let offset = match primitive.color {
            172 => -0.01,
            168 => -0.02,
            _ => 0.,
        };
        for face in &mut faces {
            let normal = (face[1] - face[0])
                .cross(face[2] - face[0])
                .normalize_or_zero();
            for p in face {
                *p += normal * offset;
            }
        }
    }
    faces
}

pub fn palette_index(surface: u8) -> usize {
    // GR1 resolves codes below 48 through shade ramps. Use a representative mid-shade
    // as albedo, with Bevy supplying face lighting instead of baking the old
    // camera-dependent shading/dither into the mesh. In particular, stone/bridge
    // code 1 is the grey ramp 8..29, not near-black palette entry 1.
    const SHADE_RAMPS: [(u8, u8); 48] = [
        (1, 12),
        (8, 29),
        (7, 27),
        (6, 25),
        (5, 23),
        (4, 21),
        (3, 19),
        (2, 17),
        (30, 44),
        (30, 42),
        (30, 40),
        (30, 38),
        (48, 59),
        (47, 57),
        (46, 55),
        (45, 53),
        (63, 74),
        (62, 73),
        (61, 72),
        (60, 71),
        (75, 89),
        (75, 87),
        (75, 85),
        (75, 83),
        (93, 104),
        (92, 102),
        (91, 100),
        (90, 98),
        (106, 109),
        (106, 108),
        (105, 107),
        (105, 106),
        (111, 114),
        (111, 113),
        (110, 112),
        (110, 111),
        (116, 119),
        (116, 118),
        (115, 117),
        (115, 116),
        (18, 26),
        (18, 26),
        (18, 26),
        (18, 26),
        (18, 26),
        (18, 26),
        (18, 26),
        (18, 26),
    ];
    SHADE_RAMPS
        .get(surface as usize)
        .map_or(surface as usize, |&(a, b)| (a as usize + b as usize) / 2)
}

/// Which scenery kinds RR draws with GR1's random ramp speckle; see
/// [speckle_colors] for the faces that speckle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speckled {
    /// Hay bales (152) always speckle.
    Always,
    /// GR1 trees, bushes, hedges, cacti (156, 160) and wood (164), and GR2
    /// trees, bushes, cacti and logs, speckle only with Classic foliage.
    Foliage,
}

pub fn speckled(kind: u8) -> Option<Speckled> {
    match kind {
        3 => Some(Speckled::Always),
        // Palm, leaf tree, bush, pier, fir, pine, cactus, fence, telephone
        // pole and both hedges.
        4 | 5 | 6 | 16 | 19 | 20 | 21 | 23 | 26 | 34 | 35 => Some(Speckled::Foliage),
        // GR2 palm, fir, birch, pine, bush, cactus, dead tree, cherry blossom
        // tree and log.
        158..=165 | 232 => Some(Speckled::Foliage),
        _ => None,
    }
}

/// The sRGB ramp, darkest first, that a face of `kind` painted `color`
/// speckles between, or `None` for a face drawn plain. Palette codes GR1
/// speckles take their palette entries ([speckle_ramp]). GR2 foliage in an
/// explicit colour c takes c and the colours a quarter and half of the way
/// from c to white, close to the spacing of the RR palette's own foliage and
/// wood ramps. As with a palette code, the plain colour is the darkest entry,
/// so speckle only lightens faces.
pub fn speckle_colors(kind: u8, color: u32, palette: &[[u8; 3]]) -> Option<[[u8; 3]; 3]> {
    speckled(kind)?;
    if let Some(ramp) = speckle_ramp(color) {
        return ramp
            .iter()
            .all(|&index| index < palette.len())
            .then(|| ramp.map(|index| palette[index]));
    }
    (kind >= 128 && color >> 24 == 1).then(|| {
        let rgb = [(color >> 16) as u8, (color >> 8) as u8, color as u8];
        std::array::from_fn(|step| rgb.map(|v| v + ((255 - u16::from(v)) * step as u16 / 4) as u8))
    })
}

/// The three palette entries, darkest first, that GR1 speckles a surface code
/// between, or `None` for a code it draws without speckle.
///
/// GR1 plots scenery per pixel. For a code `c` of 48
/// or more it writes entry `c + 2 - ⌊k⌋`, where `s` is the sine of the angle
/// between the face normal and the view ray through the pixel. Codes 152..=167
/// use `k = 1.5·(s + r)` with `r` the next value of a shared table of 256
/// `rand()/32768` floats; other codes use `k = 2.99·s`, a
/// smooth band without speckle. A face turned toward the camera therefore
/// speckles its two lightest entries, and a grazing one its two darkest.
pub fn speckle_ramp(surface: u32) -> Option<[usize; 3]> {
    (152..=167)
        .contains(&surface)
        .then(|| std::array::from_fn(|i| surface as usize + i))
}

/// Reflect and normalize the physical basis for presentation only.
pub fn car_pose(state: &crate::session::observation::State) -> Transform {
    let v = &state.values;
    let reflected = |i: usize| Vec3::new(v[i] as f32, v[i + 1] as f32, -v[i + 2] as f32);
    let forward = reflected(15).normalize();
    let right = reflected(12).cross(forward).normalize();
    let up = forward.cross(right).normalize();
    Transform::from_translation(reflected(0))
        .with_rotation(Quat::from_mat3(&Mat3::from_cols(right, up, forward)).normalize())
}

/// The Classic car shading normal: an SD vertex's authored normal at full
/// length, as the original renderer reads its length as brightness, or an HD
/// vertex's own normal. Only the Classic car shading reads it.
pub const ATTRIBUTE_GR1_NORMAL: MeshVertexAttribute =
    MeshVertexAttribute::new("Gr1Normal", 0x5252_6e6f_726d_0001, VertexFormat::Float32x3);
/// Per face, the four palette colours (packed `0x00RRGGBB` sRGB) its paint can
/// lift to. Only the Classic car shading reads it.
pub const ATTRIBUTE_GR1_RAMP: MeshVertexAttribute =
    MeshVertexAttribute::new("Gr1Ramp", 0x5252_7261_6d70_0002, VertexFormat::Uint32x4);

/// Which kind of car body a [car_mesh] builds, with each face's Classic ramp
/// (see [ATTRIBUTE_GR1_RAMP]). Both kinds carry Classic's vertex data, so
/// switching shading never rebuilds a mesh.
#[derive(Clone, Copy, Debug)]
pub enum CarFaces<'a> {
    /// Original record faces: wound around their outward side for back-face
    /// culling, layered where coplanar, with raw authored Classic normals.
    Sd(&'a [[u32; 4]]),
    /// HD faces: their own winding for double-sided materials; their Classic
    /// normals are the model's vertex normals, else the face's lit side.
    Hd(&'a [[u32; 4]]),
}

/// Expand palette faces with flat normals. HD bodies keep their winding and
/// orient normals by the authored direction for double-sided materials. SD
/// bodies follow the original: each triangle is wound counter-clockwise around
/// its outward side, the negated record-winding normal, so back-face culling
/// hides exactly the faces the original hides, and Simple lights that outward
/// side.
pub fn car_mesh(
    vertices: &[[f32; 3]],
    authored_normals: &[[f32; 3]],
    triangles: &[u32],
    paints: &[[f32; 4]],
    shading: crate::settings::CarShading,
    texcoords: Option<&[[f32; 2]]>,
    faces: CarFaces,
) -> (Mesh, Vec<[f32; 3]>) {
    // Expand shared vertices so each face retains its palette entry and has
    // one geometric normal. No scaling or recentering of the mesh.
    let (sd, ramps) = match faces {
        CarFaces::Sd(ramps) => (true, ramps),
        CarFaces::Hd(ramps) => (false, ramps),
    };
    let mut positions = Vec::new();
    let mut normals = Vec::with_capacity(triangles.len());
    let mut smooth_normals = Vec::with_capacity(triangles.len());
    let mut colors = Vec::new();
    let mut uv = Vec::new();
    let mut gr1_normals = Vec::with_capacity(triangles.len());
    let mut gr1_ramps = Vec::with_capacity(triangles.len());
    let layers = if sd {
        coplanar_layers(vertices, triangles)
    } else {
        Vec::new()
    };
    for (face, indices) in triangles.as_chunks::<3>().0.iter().enumerate() {
        let points = indices
            .iter()
            .map(|i| Vec3::from(vertices[*i as usize]))
            .collect::<Vec<_>>();
        let fallback = (points[1] - points[0])
            .cross(points[2] - points[0])
            .normalize_or_zero();
        // Degenerate triangles are legal padding in some edited packs.
        if fallback == Vec3::ZERO {
            continue;
        }
        let (order, face_normal) = if sd {
            ([indices[0], indices[2], indices[1]], -fallback)
        } else {
            // Imported HD models can wind visible faces inward. Use authored
            // normals only to select the face's side, never to smooth it.
            let authored_direction = indices
                .iter()
                .map(|i| Vec3::from(authored_normals[*i as usize]))
                .sum::<Vec3>();
            let side = if fallback.dot(authored_direction) < 0. {
                -1.
            } else {
                1.
            };
            (*indices, fallback * side)
        };
        let rgba = paints[face];
        let lift = face_normal * FACE_CLEARANCE * layers.get(face).copied().unwrap_or(0) as f32;
        for i in &order {
            let raw = authored_normals[*i as usize];
            let authored = Vec3::from(raw).normalize_or_zero();
            gr1_normals.push(if sd {
                raw
            } else if authored != Vec3::ZERO {
                authored.to_array()
            } else {
                face_normal.to_array()
            });
            gr1_ramps.push(ramps[face]);
            if let Some(texcoords) = texcoords {
                uv.push(texcoords[*i as usize]);
            }
            positions.push((Vec3::from(vertices[*i as usize]) + lift).to_array());
            normals.push(face_normal.to_array());
            smooth_normals.push(
                if authored != Vec3::ZERO {
                    authored
                } else if sd {
                    face_normal
                } else {
                    fallback
                }
                .to_array(),
            );
            colors.push(rgba);
        }
    }
    if shading == crate::settings::CarShading::Smooth {
        std::mem::swap(&mut normals, &mut smooth_normals);
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(ATTRIBUTE_GR1_NORMAL, gr1_normals)
    .with_inserted_attribute(ATTRIBUTE_GR1_RAMP, gr1_ramps);
    if texcoords.is_some() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    }
    (mesh, smooth_normals)
}

/// How far each [coplanar_layers] layer lifts an SD face off its plane.
pub const FACE_CLEARANCE: f32 = 0.002;

/// Presentation layers for SD faces that overlap another face in their plane,
/// facing the same way, which would otherwise flicker against each other. The
/// original gives each face one depth, its corners' average, so of two such
/// faces the one whose centre lies nearer the camera shows, and on a tie the
/// earlier face, as its depth test is strict.
/// Seen from above, as the race camera sees cars, the nearer centre
/// is the higher one. Each layer lifts a face [FACE_CLEARANCE] further out.
pub fn coplanar_layers(vertices: &[[f32; 3]], triangles: &[u32]) -> Vec<u32> {
    let faces: Vec<_> = triangles
        .as_chunks::<3>()
        .0
        .iter()
        .map(|indices| {
            let p = indices.map(|i| Vec3::from(vertices[i as usize]));
            let normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
            (normal != Vec3::ZERO).then_some((p, normal))
        })
        .collect();
    let overlaps = |a: usize, b: usize| {
        let (Some((pa, na)), Some((pb, nb))) = (faces[a], faces[b]) else {
            return false;
        };
        if na.dot(nb) < 0.9999 || pb.iter().any(|p| (*p - pa[0]).dot(na).abs() > 1e-3) {
            return false;
        }
        // Separating axes in the shared plane; shared edges do not overlap.
        let (u, w) = na.any_orthonormal_pair();
        let flat = |p: &[Vec3; 3]| p.map(|p| Vec2::new(p.dot(u), p.dot(w)));
        let (fa, fb) = (flat(&pa), flat(&pb));
        ![fa, fb].iter().any(|tri| {
            (0..3).any(|i| {
                let edge = tri[(i + 1) % 3] - tri[i];
                let axis = Vec2::new(-edge.y, edge.x);
                let span = |t: &[Vec2; 3]| {
                    let d = t.map(|p| p.dot(axis));
                    (d[0].min(d[1]).min(d[2]), d[0].max(d[1]).max(d[2]))
                };
                let ((a0, a1), (b0, b1)) = (span(&fa), span(&fb));
                a1 <= b0 + 1e-5 || b1 <= a0 + 1e-5
            })
        })
    };
    // Faces that lose come first: lower centres, then later faces on a tie.
    let mut order: Vec<usize> = (0..faces.len()).filter(|&f| faces[f].is_some()).collect();
    let height = |f: usize| {
        let (p, _) = faces[f].unwrap();
        ((p[0].y + p[1].y + p[2].y) / 3. * 1e4).round() as i64
    };
    order.sort_by_key(|&f| (height(f), std::cmp::Reverse(f)));
    let mut layers = vec![0; faces.len()];
    for (k, &f) in order.iter().enumerate() {
        layers[f] = order[..k]
            .iter()
            .filter(|&&g| overlaps(f, g))
            .map(|&g| layers[g] + 1)
            .max()
            .unwrap_or(0);
    }
    layers
}

/// Desktop and browser bodies share paint response. HD bodies stay
/// double-sided; SD bodies cull their back faces (see [car_mesh]).
pub fn car_material() -> StandardMaterial {
    StandardMaterial {
        perceptual_roughness: 0.65,
        reflectance: 0.1,
        cull_mode: None,
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn hd_mixed_winding_keeps_authored_face_direction_and_palette_paint() {
        let vertices = [[0., 0., 0.], [1., 0., 0.], [0., 0., 1.]];
        let authored = [[0., 1., 0.]; 3];
        // Opposite winding on otherwise identical legal legacy faces, followed
        // by a degenerate padding face that must never emit NaN normals.
        let indices = [0, 1, 2, 0, 2, 1, 0, 0, 0];
        let paint = [[0.8, 0.1, 0.02, 1.], [0.02, 0.2, 0.8, 1.], [0.; 4]];
        let (mesh, alternate) = car_mesh(
            &vertices,
            &authored,
            &indices,
            &paint,
            crate::settings::CarShading::Simple,
            None,
            CarFaces::Hd(&[[1; 4], [2; 4], [3; 4]]),
        );
        assert_eq!(mesh.count_vertices(), 6);
        // Every face carries its own Classic ramp, and its authored normal.
        assert_eq!(
            mesh.attribute(ATTRIBUTE_GR1_RAMP),
            Some(&VertexAttributeValues::Uint32x4(
                [[1; 4]; 3].into_iter().chain([[2; 4]; 3]).collect()
            ))
        );
        assert_eq!(
            mesh.attribute(ATTRIBUTE_GR1_NORMAL),
            Some(&VertexAttributeValues::Float32x3(vec![[0., 1., 0.]; 6]))
        );
        let Some(VertexAttributeValues::Float32x3(normals)) =
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("car normals missing")
        };
        assert!(normals.iter().all(|&n| Vec3::from(n) == Vec3::Y));
        assert_eq!(alternate, [[0., 1., 0.]; 6]);
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("car positions missing")
        };
        assert_eq!(
            positions,
            &indices[..6]
                .iter()
                .map(|&i| vertices[i as usize])
                .collect::<Vec<_>>()
        );
        let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("car paint missing")
        };
        assert_eq!(
            colors,
            &[paint[0], paint[0], paint[0], paint[1], paint[1], paint[1]]
        );
        let material = car_material();
        assert_eq!(material.cull_mode, None);
        // Authored normals already select the lit side; flipping them again
        // according to winding would darken the same faces this test covers.
        assert!(!material.double_sided);
        assert_eq!(material.perceptual_roughness, 0.65);
        assert_eq!(material.reflectance, 0.1);
    }

    #[test]
    fn displayed_car_points_land_where_generally_draws_them() {
        // A turned and tilted car: GeneRally's right/up/forward basis.
        let up = Vec3::new(0.2, 0.9, 0.1).normalize();
        let right = up.cross(Vec3::new(0.6, 0., 0.8)).normalize();
        let forward = right.cross(up);
        let position = Vec3::new(40., 2., 70.);
        let mut state = crate::session::observation::State { values: [0.; 25] };
        for (offset, v) in [(0, position), (9, right), (12, up), (15, forward)] {
            for (i, c) in v.to_array().into_iter().enumerate() {
                state.values[offset + i] = f64::from(c);
            }
        }
        let pose = car_pose(&state);
        for local in [[1., 0., 0.], [0.4, 0.6, -1.5], [-0.8, 0.2, 2.]] {
            let generally = position + right * local[0] + up * local[1] + forward * local[2];
            let shown =
                pose.transform_point(Vec3::from(crate::car_visual::record_to_display(local)));
            // The presentation world reflects GeneRally's Z.
            let expected = generally * Vec3::new(1., 1., -1.);
            assert!(
                shown.distance(expected) < 1e-4,
                "{local:?}: {shown} vs {expected}"
            );
        }
    }

    #[test]
    fn sd_faces_wind_around_their_outward_side_and_carry_original_vertex_data() {
        // A roof whose record winding faces down, so its outward side is up.
        let vertices = [[0., 0.5, 0.], [1., 0.5, 0.], [0., 0.5, 1.]];
        // Raw authored normals keep their length; the second is unusable.
        let authored = [[0., 2., 0.], [0., 0., 0.], [0.3, 0.4, 0.]];
        let ramps = [[1, 2, 3, 4]];
        let (mesh, smooth) = car_mesh(
            &vertices,
            &authored,
            &[0, 1, 2],
            &[[0.5, 0.5, 0.5, 1.]],
            crate::settings::CarShading::Simple,
            None,
            CarFaces::Sd(&ramps),
        );
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("car positions missing")
        };
        let p = positions.iter().map(|&p| Vec3::from(p)).collect::<Vec<_>>();
        assert_eq!(positions, &[vertices[0], vertices[2], vertices[1]]);
        // Counter-clockwise seen from above: back-face culling keeps the roof.
        assert_eq!((p[1] - p[0]).cross(p[2] - p[0]).normalize(), Vec3::Y);
        let Some(VertexAttributeValues::Float32x3(normals)) =
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("car normals missing")
        };
        assert!(normals.iter().all(|&n| Vec3::from(n) == Vec3::Y));
        let expected = [Vec3::Y, Vec3::new(0.6, 0.8, 0.), Vec3::Y];
        assert!(
            smooth
                .iter()
                .zip(expected)
                .all(|(&n, e)| Vec3::from(n).distance(e) < 1e-6)
        );
        let Some(VertexAttributeValues::Float32x3(gr1)) = mesh.attribute(ATTRIBUTE_GR1_NORMAL)
        else {
            panic!("original normals missing")
        };
        assert_eq!(gr1, &[authored[0], authored[2], authored[1]]);
        let Some(VertexAttributeValues::Uint32x4(ramp)) = mesh.attribute(ATTRIBUTE_GR1_RAMP) else {
            panic!("original ramps missing")
        };
        assert_eq!(ramp, &[ramps[0]; 3]);
    }
}
