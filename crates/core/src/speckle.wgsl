#define_import_path reverserally::speckle

#import bevy_pbr::mesh_view_bindings::view

// Speckle cells never shrink below this many pixels, so they cannot shimmer.
const SPECKLE_MIN_PIXELS: f32 = 1.0;

fn speckle_hash(x: i32, y: i32, z: u32) -> f32 {
    var h = (bitcast<u32>(x) * 0x8da6b343u) ^ (bitcast<u32>(y) * 0xd8163841u) ^ (z * 0xcb1ab31fu);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h >> 8u) / 16777216.0;
}

// GR1's hay (visual_mesh::speckle_ramp): each cell takes ramp entry
// 2 - floor(1.5 * (s + r)), counting from the darkest, where s is the sine of
// the angle between the face normal and the view ray and r a random value per
// cell. GR1's cells are screen pixels of its static background. These are
// square cells anchored to the face, in power-of-two world sizes chosen from
// the pixel footprint; between sizes, each coarse cell dissolves into its four
// finer cells by its own random threshold, so zooming never fades or pops.
fn speckle(
    ramp_dark: vec3<f32>,
    ramp_mid: vec3<f32>,
    ramp_light: vec3<f32>,
    world: vec3<f32>,
    dx: vec3<f32>,
    dy: vec3<f32>,
    world_normal: vec3<f32>,
) -> vec3<f32> {
    let normal = normalize(world_normal);
    // Tops and bottoms use world X/Z; sides run along the face and up.
    var u = vec3<f32>(1.0, 0.0, 0.0);
    var v = vec3<f32>(0.0, 0.0, 1.0);
    var orientation = select(0u, 1u, normal.y < 0.0);
    if abs(normal.y) < 0.7 {
        u = normalize(vec3<f32>(-normal.z, 0.0, normal.x));
        v = vec3<f32>(0.0, 1.0, 0.0);
        orientation = 2u;
    }
    let p = vec2<f32>(dot(world, u), dot(world, v));
    let footprint = max(
        max(length(vec2<f32>(dot(dx, u), dot(dx, v))), length(vec2<f32>(dot(dy, u), dot(dy, v)))),
        1e-6,
    );
    // The finest allowed size is 2^level, holding a share level - x of cells.
    let x = log2(footprint * SPECKLE_MIN_PIXELS);
    let level = ceil(x);
    let coarse_size = exp2(level + 1.0);
    let coarse = vec2<i32>(floor(p / coarse_size));
    let fine = speckle_hash(coarse.x, coarse.y, orientation * 4096u + 0x800u) < level - x;
    let size = select(coarse_size, coarse_size * 0.5, fine);
    let cell = vec2<i32>(floor(p / size));
    let size_key = u32(clamp(i32(level) + select(1, 0, fine) + 1024, 0, 2047));
    let r = speckle_hash(cell.x, cell.y, orientation * 4096u + size_key);
    let facing = dot(normal, normalize(world - view.world_position.xyz));
    let s = sqrt(max(0.0, 1.0 - facing * facing));
    let k = floor(1.5 * (s + r));
    return select(select(ramp_dark, ramp_mid, k < 1.5), ramp_light, k < 0.5);
}
