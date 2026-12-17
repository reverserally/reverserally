#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
    mesh_view_bindings::{lights, view},
    pbr_types,
}
#ifdef DISTANCE_FOG
#import bevy_pbr::{pbr_functions::apply_fog, mesh_view_bindings::fog}
#endif
#import reverserally::speckle::speckle

struct Outside {
    // X/Y: track-axis origin of `shade`; Z: its extent; W: shade strength.
    shade: vec4<f32>,
    // X: 1 for land, 0 for vegetation; Y: texture alpha below which vegetation
    // is cut away; Z: share of direct light reaching vegetation; W: Classic
    // land colours, or vegetation speckles its ramps.
    mode: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> outside: Outside;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var shade: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var shade_sampler: sampler;
// Foliage speckle ramps, one column each, darkest row first; a face's UV.x
// is one plus its column, or zero for a plain face.
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var ramps: texture_2d<f32>;

const PI: f32 = 3.141592653589793;

// Sun or moon, scaled by `direct`, and ambient light on a diffuse surface.
// 0.47 approximates the diffuse ambient scale of Bevy's split-sum response at
// full roughness.
fn light_at(n: vec3<f32>, direct: f32) -> vec3<f32> {
    var light = lights.ambient_color.rgb * 0.47;
    for (var i: u32 = 0u; i < lights.n_directional_lights; i = i + 1u) {
        let sun = lights.directional_lights[i];
        light += sun.color.rgb * max(dot(n, sun.direction_to_light), 0.0) * direct / PI;
    }
    return light * view.exposure;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, front);
    // Derivatives stay in uniform control flow.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    var out: FragmentOutput;
    if outside.mode.x == 0.0 {
#ifdef OUTSIDE_CUT
        if pbr.material.base_color.a < outside.mode.y {
            discard;
        }
#endif
#ifdef VERTEX_UVS_A
        // Classic foliage, as on the track's own trees.
        let ramp = i32(round(in.uv.x)) - 1;
        if outside.mode.w > 0.0 && ramp >= 0 {
            pbr.material.base_color = vec4<f32>(
                speckle(
                    textureLoad(ramps, vec2<i32>(ramp, 0), 0).rgb,
                    textureLoad(ramps, vec2<i32>(ramp, 1), 0).rgb,
                    textureLoad(ramps, vec2<i32>(ramp, 2), 0).rgb,
                    in.world_position.xyz, dx, dy, in.world_normal),
                pbr.material.base_color.a,
            );
        }
#endif
        // Without shadow maps, a share of each tree's leaves stands in the
        // shade of others, as in the track's own woods. Canopy textures bake
        // their own shade and take it all.
        let light = light_at(pbr.N, outside.mode.z);
        out.color = main_pass_post_lighting_processing(
            pbr, vec4<f32>(pbr.material.base_color.rgb * light, 1.0));
        return out;
    }
    let light = light_at(pbr.N, 1.0);
    let world = in.world_position.xyz;
    let p = vec2<f32>(world.x, -world.z);
    let contact = textureSample(shade, shade_sampler, (p - outside.shade.xy) / outside.shade.z).r;
    let albedo = pbr.material.base_color.rgb * (1.0 - outside.shade.w * contact);
    // Like the track's ground. Classic palette entries are display colours,
    // applied to a tone-mapped neutral receiver; other filters light their
    // lifted colours as reflectance.
    if outside.mode.w == 0.0 {
        out.color = main_pass_post_lighting_processing(pbr, vec4<f32>(albedo * light, 1.0));
        return out;
    }
    let fogged = (pbr.material.flags & pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT) != 0u;
    pbr.material.flags &= ~pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    let neutral = main_pass_post_lighting_processing(pbr, vec4<f32>(vec3<f32>(0.18) * light, 1.0));
    out.color = vec4<f32>(neutral.rgb * albedo / 0.46, 1.0);
#ifdef DISTANCE_FOG
    if fogged {
        out.color = apply_fog(fog, out.color, world, view.world_position.xyz, pbr.frag_coord.xy);
    }
#endif
    return out;
}
