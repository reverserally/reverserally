#define_import_path reverserally::paint_tonemapping

#import bevy_pbr::{
    pbr_types::PbrInput,
    pbr_functions::main_pass_post_lighting_processing,
}
#ifdef DISTANCE_FOG
#import bevy_pbr::{pbr_functions::apply_fog, mesh_view_bindings, pbr_types}
#endif

fn post_lighting(mut_pbr: PbrInput, color: vec4<f32>) -> vec4<f32> {
    var pbr = mut_pbr;
    var lit = color;
#ifdef TONEMAP_IN_SHADER
#ifdef DISTANCE_FOG
    if ((pbr.material.flags & pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT) != 0u) {
        lit = apply_fog(mesh_view_bindings::fog, lit, pbr.world_position.xyz,
            mesh_view_bindings::view.world_position.xyz, pbr.frag_coord.xy);
        pbr.material.flags &= ~pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    }
#endif
    // Preserve lit colour proportions while the camera's neutral tone curve
    // bounds the strongest channel. Lighting and fog precede the curve; shared
    // processing still owns exposure, debanding and alpha premultiplication.
    let rgb = max(lit.rgb, vec3<f32>(0.0));
    let peak = max(rgb.r, max(rgb.g, rgb.b));
    let mapped = main_pass_post_lighting_processing(pbr, vec4<f32>(vec3<f32>(peak), lit.a));
    return vec4<f32>(mapped.rgb * (rgb / max(peak, 1e-6)), mapped.a);
#else
    return main_pass_post_lighting_processing(pbr, lit);
#endif
}
