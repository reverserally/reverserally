// Rain streaks and snowflakes moved from their square, seed and rank. See
// precipitation_material.rs; render/weather.rs builds the mesh.
#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
}

struct Fall {
    // X: seconds; Y: intensity; Z: drops shown per square; W: 1 for snow.
    motion: vec4<f32>,
    // X: width unit; Y: precipitation brightness; Z: ground cells per side; W: world size.
    look: vec4<f32>,
    heights: array<vec4<f32>, 273>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> fall: Fall;

// Height of the falling band and side of a square, as in render/weather.rs.
const BAND: f32 = 24.0;
const TILE: f32 = 32.0;
const TAU: f32 = 6.283185307179586;

// Mix each coordinate's salt before hashing. Nearby additive salts correlate
// X/Z and become visible as bands in a dense downpour.
fn hash(i: u32, salt: u32) -> f32 {
    var v = (i * 374761393u) ^ (salt * 668265263u);
    v = (v ^ (v >> 13u)) * 1274126177u;
    return f32(v ^ (v >> 16u)) / 4294967295.0;
}

fn height_at(i: u32) -> f32 {
    return fall.heights[i / 4u][i % 4u];
}

// Ground under a render-space point, whose Z is minus the track's. Outside
// the track the edge height continues.
fn ground(x: f32, z: f32) -> f32 {
    let side = fall.look.z;
    let cells = u32(side);
    let u = clamp(x * side / fall.look.w, 0.0, side);
    let v = clamp(-z * side / fall.look.w, 0.0, side);
    let ix = min(u32(u), cells - 1u);
    let iz = min(u32(v), cells - 1u);
    let a = u - f32(ix);
    let b = v - f32(iz);
    let row = cells + 1u;
    let near = mix(height_at(iz * row + ix), height_at(iz * row + ix + 1u), a);
    let far = mix(height_at((iz + 1u) * row + ix), height_at((iz + 1u) * row + ix + 1u), a);
    return mix(near, far, b);
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let time = fall.motion.x;
    let intensity = fall.motion.y;
    let snow = fall.motion.w > 0.5;
    // Position: the square's X/Z origin and the drop's rank. UV: its corner.
    // Colour R: its 24-bit seed, exact in f32.
    let origin = vertex.position.xy;
    let corner = vertex.uv;
    let key = u32(vertex.color.r);
    var speed = 35.0;
    if snow {
        speed = (3.5 + intensity * 1.5) * (0.75 + hash(key, 151u) * 0.5);
    }
    // Each fall starts somewhere new in the square, hiding the return to the top.
    let fallen = hash(key, 71u) * BAND + time * speed;
    let cycle = floor(fallen / BAND);
    let height = BAND - (fallen - cycle * BAND);
    let seconds = (fallen - cycle * BAND) / speed;
    let drop = key + u32(cycle) * 0x9e3779b9u;
    var p = vec3<f32>(origin.x + hash(drop, 31u) * TILE, 0.0, origin.y + hash(drop, 97u) * TILE);
    // Face the camera so rotating the view cannot turn drops edge-on.
    let right = normalize(view.world_from_view[0].xyz);
    let up = normalize(view.world_from_view[1].xyz);
    var offset: vec3<f32>;
    var color: vec4<f32>;
    if snow {
        // Drifting downwind while each flake sways on its own phase.
        let phase = hash(drop, 173u) * TAU;
        let sway = 0.35 + hash(drop, 191u) * 0.45;
        let t = seconds * (0.75 + hash(drop, 211u) * 0.5);
        p.x += seconds * (0.8 + intensity * 1.6) + sin(t * 1.3 + phase) * sway;
        p.z += cos(t * 0.9 + phase * 1.7) * sway * 0.6;
        let radius = fall.look.x * (2.6 + hash(drop, 229u) * 2.6) * (0.85 + intensity * 0.35);
        offset = (right * corner.x + up * corner.y) * radius;
        // Fade in at the top and out at the ground, where flakes come and go;
        // a soft rim reads as a round flake.
        var alpha = (0.6 + intensity * 0.35) * (0.55 + hash(drop, 123u) * 0.45)
            * min((BAND - height) / 4.0, 1.0) * min(height / 1.5, 1.0);
        if dot(corner, corner) > 0.25 {
            alpha *= 0.3;
        }
        // Above one, so tonemapped flakes stay brighter than sunlit snow.
        color = vec4<f32>(vec3<f32>(1.45, 1.5, 1.56) * fall.look.y, alpha);
    } else {
        p.x += seconds * 2.0;
        let width = right * fall.look.x * (0.75 + intensity * 0.5);
        let streak = vec3<f32>(0.18 + intensity * 0.25, -1.4 - intensity * 1.7, 0.0);
        offset = width * corner.x + streak * corner.y;
        let alpha = (0.3 + intensity * 0.3) * (0.65 + hash(drop, 123u) * 0.35);
        color = vec4<f32>(vec3<f32>(0.6, 0.72, 0.85) * fall.look.y, alpha * mix(0.12, 1.0, corner.y));
    }
    p.y = ground(p.x, p.z) - 0.5 + height;
    // Drops beyond the current intensity collapse to one point and draw nothing.
    var world = p + offset;
    if vertex.position.z >= fall.motion.z {
        world = vec3<f32>(origin.x, -1.0e4, origin.y);
    }
    out.world_position = vec4<f32>(world, 1.0);
    out.position = position_world_to_clip(world);
    out.world_normal = vec3<f32>(0.0, 0.0, 1.0);
#ifdef VERTEX_UVS_A
    out.uv = vertex.uv;
#endif
#ifdef VERTEX_COLORS
    out.color = color;
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = vertex.instance_index;
#endif
    return out;
}
