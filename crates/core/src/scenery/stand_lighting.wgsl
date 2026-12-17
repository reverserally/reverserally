#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}
#import reverserally::paint_tonemapping::post_lighting
#import reverserally::light_fade
#import reverserally::speckle::speckle

struct StandUniform { strength: vec4<f32>, ramp: array<vec4<f32>, 3> }
#ifdef BINDLESS
#import bevy_pbr::mesh_bindings::mesh
struct StandIndices { fill: u32 }
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<storage> fill_indices: array<StandIndices>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<storage> fills: array<StandUniform>;
#else
@group(#{MATERIAL_BIND_GROUP}) @binding(50) var<uniform> fill_uniform: StandUniform;
#endif

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, front);
    // Derivatives stay in uniform control flow.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
#ifdef BINDLESS
    let slot = mesh[in.instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
    let stand = fills[fill_indices[slot].fill];
#else
    let stand = fill_uniform;
#endif
    let fill = stand.strength;
    if fill.z > 0.0 {
        pbr.material.base_color = vec4<f32>(
            speckle(stand.ramp[0].rgb, stand.ramp[1].rgb, stand.ramp[2].rgb,
                in.world_position.xyz, dx, dy, in.world_normal),
            pbr.material.base_color.a,
        );
    }
    // Only the recorded dusk/dawn strength changes during play. It is per mesh
    // instance, so the material and its pipelines stay unchanged.
    let fade = light_fade::strength(in.instance_index);
    if fill.x > 0.0 {
        // Fixture glow: scale the authored emission, retaining its exposure weight.
        pbr.material.emissive = vec4<f32>(pbr.material.emissive.rgb * fade, pbr.material.emissive.a);
    } else {
#ifdef VERTEX_UVS_A
        // RGB remains the palette's linear reflectance. UV.x packs stand/bridge
        // fill and the stand's own lighting; UV.y holds warm streetlamp pools.
        // UV_B keeps warm and cool window spill separate.
        // Emission adds this cached illumination without another per-pixel light loop.
        // Alpha is Bevy's emissive exposure weight, not surface opacity. Treat the
        // cached light as physical illumination so camera exposure still applies.
        var illumination = vec3<f32>(3600.0, 3420.0, 3060.0) * in.uv.x
            + vec3<f32>(3600.0, 2054.0, 530.0) * in.uv.y;
#ifdef VERTEX_UVS_B
        illumination += vec3<f32>(600.0, 411.0, 189.0) * in.uv_b.x
            + vec3<f32>(360.0, 460.0, 600.0) * in.uv_b.y;
#endif
        pbr.material.emissive = vec4<f32>(pbr.material.base_color.rgb * illumination * fade, 1.0);
#endif
    }
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    if fill.y > 0.0 {
        out.color = post_lighting(pbr, out.color);
    } else {
        out.color = main_pass_post_lighting_processing(pbr, out.color);
    }
    return out;
}
