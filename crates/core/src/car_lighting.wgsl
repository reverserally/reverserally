#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::apply_pbr_lighting,
    pbr_types::PbrInput,
    mesh_view_bindings::{view, lights},
}
#import reverserally::paint_tonemapping::post_lighting
#import reverserally::light_fade
#ifdef GR1_ORIGINAL
#import bevy_pbr::{
    mesh_functions,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT,
    view_transformations::position_world_to_clip,
}
#endif
struct FillUniform { grid: vec4<f32>, reflective: u32 }
#ifdef BINDLESS
#import bevy_render::bindless::{bindless_textures_2d, bindless_samplers_filtering}
#import bevy_pbr::mesh_bindings::mesh
struct FillIndices { fill: u32, lightmap: u32, light_sampler: u32, heights: u32 }
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<storage> fill_indices: array<FillIndices>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<storage> fills: array<FillUniform>;
#else
@group(#{MATERIAL_BIND_GROUP}) @binding(50) var<uniform> fill_uniform: FillUniform;
@group(#{MATERIAL_BIND_GROUP}) @binding(51) var lightmap: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(52) var light_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(53) var heights: texture_2d<f32>;
#endif

// Analytic sky reflection with a thin bright horizon and a tight sun glint.
// Do this after paint tone mapping so the palette ramps stay intact.
fn clear_coat(color: vec4<f32>, normal: vec3<f32>, eye: vec3<f32>, index: u32) -> vec4<f32> {
#ifdef BINDLESS
    let slot = mesh[index].material_and_lightmap_bind_group_slot & 0xffffu;
    let enabled = fills[fill_indices[slot].fill].reflective;
#else
    let enabled = fill_uniform.reflective;
#endif
    if enabled == 0u || dot(normal, normal) < 0.0001 { return color; }
    let n = normalize(normal);
    let r = reflect(-eye, n);
    let rim = pow(1.0 - clamp(abs(dot(n, eye)), 0.0, 1.0), 3.0);
    let sky = smoothstep(-0.15, 0.25, r.y);
    let horizon = exp(-abs(r.y - 0.14) * 7.5);
    let daylight = 1.0 - light_fade::strength(index);
    var reflection = mix(vec3<f32>(0.14, 0.21, 0.28), vec3<f32>(0.53, 0.75, 1.0), sky)
        * (0.036 + 0.28 * rim + 0.105 * horizon) * (0.22 + 0.78 * daylight);
    if lights.n_directional_lights > 0u {
        let sun = lights.directional_lights[0].direction_to_light;
        reflection += vec3<f32>(1.0, 0.87, 0.61) * pow(max(dot(r, sun), 0.0), 36.0) * daylight;
    }
    return vec4<f32>(color.rgb + (1.0 - color.rgb) * reflection * 0.45, color.a);
}

// Texture handles stay at their call sites: passing a bindless texture or
// sampler element to a function crashes NVIDIA's Vulkan shader compiler.
fn height_uv(size: vec2<u32>, uv: vec2<f32>) -> vec2<f32> {
    let texels = vec2<f32>(size);
    return (uv * (texels - 1.0) + 0.5) / texels;
}

fn decode_height(packed: vec2<f32>) -> f32 {
    return dot(packed, vec2<f32>(256.0, 1.0)) * (18.0 * 255.0 / 65535.0);
}

// Add the terrain's cached ground-level illumination as emission.
fn add_fill(pbr: ptr<function, PbrInput>, instance_index: u32) {
#ifdef BINDLESS
    let slot = mesh[instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
    let indices = fill_indices[slot];
    let grid = fills[indices.fill].grid;
#else
    let grid = fill_uniform.grid;
#endif
    // W enables the cached field; the recorded dusk/dawn strength is per mesh.
    let fade = grid.w * light_fade::strength(instance_index);
    if fade > 0.0 {
        let world_position = (*pbr).world_position;
        let uv = (vec2<f32>(world_position.x, -world_position.z) - grid.xy) / grid.z;
        if all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)) {
#ifdef BINDLESS
            let field = textureSampleLevel(bindless_textures_2d[indices.lightmap], bindless_samplers_filtering[indices.light_sampler], uv, 0.0);
            let heights_uv = height_uv(textureDimensions(bindless_textures_2d[indices.heights]), uv);
            let terrain_height = decode_height(textureSampleLevel(bindless_textures_2d[indices.heights], bindless_samplers_filtering[indices.light_sampler], heights_uv, 0.0).rg);
#else
            let field = textureSampleLevel(lightmap, light_sampler, uv, 0.0);
            let terrain_height = decode_height(textureSampleLevel(heights, light_sampler, height_uv(textureDimensions(heights), uv), 0.0).rg);
#endif
            let above = max(world_position.y - terrain_height - 1.0, 0.0);
            let height_fade = 1.0 / (1.0 + above * above / 16.0);
            // Retain face shading and dark undersides while giving side panels
            // a restrained share of the ground-level diffuse field.
            let facing = max(0.25 + 0.75 * (*pbr).N.y, 0.0);
            let illumination = vec3<f32>(3600.0, 3420.0, 3060.0) * field.r
                + vec3<f32>(600.0, 411.0, 189.0) * field.g
                + vec3<f32>(360.0, 460.0, 600.0) * field.b
                + vec3<f32>(3600.0, 2054.0, 530.0) * field.a;
            // Like the ground, the fill follows camera exposure. Emissive alpha
            // is Bevy's exposure weight: lamp polygons keep their own unexposed
            // glow, so express the exposed fill in the material's weight.
            let weight = mix(1.0, view.exposure, (*pbr).material.emissive.a);
            let fill = (*pbr).material.base_color.rgb * illumination * fade * facing * height_fade;
            (*pbr).material.emissive += vec4<f32>(fill * view.exposure / weight, 0.0);
        }
    }
}

#ifdef GR1_ORIGINAL
// GeneRally's car shading:
// each vertex's authored normal, at full length, is compared with a light
// above the camera; faces turned toward it lift the face's palette slot by up
// to two entries. The lift is interpolated linearly on screen and truncated.
// HD bodies supply their own unit vertex normals and a ramp per face.
struct OriginalVertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) ramp: vec4<u32>,
}

struct OriginalOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) @interpolate(linear) shade: f32,
    @location(2) @interpolate(flat) ramp: vec4<u32>,
    @location(3) @interpolate(flat) instance_index: u32,
    @location(4) coat_normal: vec3<f32>,
}

@vertex
fn vertex(v: OriginalVertex) -> OriginalOutput {
    let world_from_local = mesh_functions::get_world_from_local(v.instance_index);
    let world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(v.position, 1.0),
    );
    // Turn the normal with the car but keep its length: GeneRally's brightness.
    let normal = mat3x3<f32>(
        world_from_local[0].xyz,
        world_from_local[1].xyz,
        world_from_local[2].xyz,
    ) * v.normal;
    // The light sits above the camera by the vertex's view depth, so it falls
    // more steeply than the view: tops light up, sides facing the camera less.
    let to_vertex = world_position.xyz - view.world_position;
    let depth = dot(to_vertex, -view.world_from_view[2].xyz);
    let light = to_vertex - vec3<f32>(0.0, depth, 0.0);
    let facing = dot(normal, light) / (length(light) + 0.001);
    var out: OriginalOutput;
    out.position = position_world_to_clip(world_position.xyz);
    out.world_position = world_position;
    out.coat_normal = normal;
    out.shade = select(0.0, 2.99 * facing * facing, facing < 0.0);
    out.ramp = v.ramp;
    out.instance_index = v.instance_index;
    return out;
}

// Taller than nine in ten car bodies, lower than tree canopies, stand roofs
// and bridges. Under a low sun the lookup stops 8 m along the ray, past the
// length of a car.
const SHADOW_LIFT: f32 = 1.5;
const MAX_SHADOW_REACH: f32 = 8.0;

fn srgb_to_linear(packed: u32) -> vec3<f32> {
    let srgb = vec3<f32>(
        f32((packed >> 16u) & 255u),
        f32((packed >> 8u) & 255u),
        f32(packed & 255u),
    ) / 255.0;
    return select(pow((srgb + 0.055) / 1.055, vec3<f32>(2.4)), srgb / 12.92, srgb <= vec3<f32>(0.04045));
}

@fragment
fn fragment(in: OriginalOutput) -> FragmentOutput {
    let albedo = srgb_to_linear(in.ramp[min(u32(max(in.shade, 0.0)), 3u)]);
    var standard: VertexOutput;
    standard.position = in.position;
    standard.world_position = in.world_position;
    standard.world_normal = vec3<f32>(0.0, 1.0, 0.0);
#ifdef VERTEX_UVS_A
    standard.uv = vec2<f32>(0.0);
#endif
#ifdef VERTEX_UVS_B
    standard.uv_b = vec2<f32>(0.0);
#endif
#ifdef VERTEX_TANGENTS
    standard.world_tangent = vec4<f32>(1.0, 0.0, 0.0, 1.0);
#endif
#ifdef VERTEX_COLORS
    standard.color = vec4<f32>(1.0);
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    standard.instance_index = in.instance_index;
#endif
#ifdef VISIBILITY_RANGE_DITHER
    standard.visibility_range_dither = 0;
#endif
    // The palette colour itself at every time of day, like the original,
    // darkened only by the share of the scene's light that shadows remove.
    // Lighting runs for a level surface, so no shading crosses the body.
    var pbr = pbr_input_from_standard_material(standard, true);
    let emissive = pbr.material.emissive;
    pbr.material.base_color = vec4<f32>(albedo, pbr.material.base_color.a);
    pbr.material.metallic = 0.0;
    pbr.material.perceptual_roughness = 1.0;
    pbr.material.reflectance = vec3<f32>(0.0);
    pbr.material.emissive = vec4<f32>(0.0);
    pbr.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    pbr.N = pbr.world_normal;
    // Only scenery above the car shades it, never its own body: the shadow
    // lookup moves up the sun's ray until it is SHADOW_LIFT higher. Read at
    // the face itself, the car's own shadow would speckle faces turned from
    // the sun and darken one side of the car by its heading.
    if lights.n_directional_lights > 0u {
        let to_sun = lights.directional_lights[0].direction_to_light;
        if to_sun.y > 0.0 {
            let reach = SHADOW_LIFT / max(to_sun.y, SHADOW_LIFT / MAX_SHADOW_REACH);
            pbr.world_position += vec4<f32>(to_sun * reach, 0.0);
        }
    }
    let lit = apply_pbr_lighting(pbr).rgb;
    var open = pbr;
    open.flags &= ~MESH_FLAGS_SHADOW_RECEIVER_BIT;
    let unshadowed = apply_pbr_lighting(open).rgb;
    let weights = vec3<f32>(0.2126, 0.7152, 0.0722);
    let shadow = clamp(dot(lit, weights) / max(dot(unshadowed, weights), 1e-6), 0.0, 1.0);
    // A lamp's glow, exposed and tone-mapped as Simple shows it, without fog,
    // adds to its palette colour.
    var glow = vec3<f32>(0.0);
    let emitted = emissive.rgb * pbr.material.base_color.a
        * mix(1.0, view.exposure, emissive.a);
    if any(emitted > vec3<f32>(0.0)) {
        var lamp = pbr;
        lamp.material.flags &= ~STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
        glow = post_lighting(lamp, vec4<f32>(emitted, 1.0)).rgb;
    }
    var out: FragmentOutput;
    // Shown as is: no exposure, tone curve or fog, as the palette is final.
    out.color = vec4<f32>(min(albedo * shadow + glow, vec3<f32>(1.0)), pbr.material.base_color.a);
    out.color = clear_coat(out.color, in.coat_normal, pbr.V, in.instance_index);
    return out;
}
#else
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, front);
    add_fill(&pbr, in.instance_index);
    var out: FragmentOutput;
    out.color = post_lighting(pbr, apply_pbr_lighting(pbr));
    out.color = clear_coat(out.color, pbr.N, pbr.V, in.instance_index);
    return out;
}
#endif
