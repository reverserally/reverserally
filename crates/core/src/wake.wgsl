#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::apply_pbr_lighting,
}
#import reverserally::paint_tonemapping::post_lighting
#import reverserally::water_sky::{
    WaterSky, view_eye, noise, sky_reflection, sun_glint, fogged,
}
#import reverserally::cloud_shadow::cloud_shadow

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> sky: WaterSky;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var clouds: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var clouds_sampler: sampler;

// Diverging-arm profile across a strip, from its outer edge (0) to its inner
// edge (1): a broad crest and the darker trough inside it.
fn crest_band(across: f32) -> f32 {
    return smoothstep(0.0, 0.3, across) * (1.0 - smoothstep(0.4, 0.64, across));
}
fn trough_band(across: f32) -> f32 {
    return smoothstep(0.48, 0.7, across) * (1.0 - smoothstep(0.84, 1.0, across));
}

// Car wake strips. UV x is half the travelled path distance, fixed when
// sampled, so foam does not slide along the wake. UV y runs across a strip.
// UV B holds the normalised age and the strip kind: 0 for a diverging arm,
// 1 for stern churn. Vertex alpha carries wake strength and the shoreline clip.
// The normal holds an arm's outward direction across the water.
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, front);
    var strength = 1.0;
    var age = 0.0;
    var kind = 0.0;
#ifdef VERTEX_COLORS
    strength = in.color.a;
#endif
#ifdef VERTEX_UVS_B
    age = in.uv_b.x;
    kind = in.uv_b.y;
#endif
    let world = in.world_position.xyz;
    let t = sky.clock.x;
    let footprint = max(length(fwidth(world.xz)), 1e-4);
    let along = in.uv.x;
    let across = in.uv.y;
    let outward = normalize(in.world_normal.xz + vec2<f32>(1e-5, 0.0));
    let n1 = noise(world.xz * 1.9 + vec2<f32>(t * 0.21, -t * 0.13));
    let n2 = noise(world.xz * 4.7 - vec2<f32>(t * 0.33, t * 0.17));
    let breakup = n1 * 0.62 + n2 * 0.38;
    // Foam thins and breaks into patches as it ages.
    let erosion = mix(0.3, 0.78, age);

    var foam = 0.0;
    var crest = 0.0;
    var trough = 0.0;
    var slope = vec2<f32>(0.0);
    if kind < 0.5 {
        crest = crest_band(across);
        trough = trough_band(across);
        // Short diagonal whitecaps en echelon along the arm, like the feathered
        // divergent waves of a boat's Kelvin wake rather than a painted line.
        // Fresh water near the bow foams more continuously.
        // Noise bends and breaks the crests so they never form a dashed line.
        let stripe = fract(along * 1.7 + across * 1.3 + n1 * 1.3 + n2 * 0.6);
        let length = 0.25 + 0.3 * n2;
        let dash = smoothstep(0.0, 0.08, stripe) * (1.0 - smoothstep(length, length + 0.2, stripe));
        let caps = mix(dash, 1.0, 0.4 * (1.0 - age));
        let whitecaps = smoothstep(erosion, erosion + 0.2, breakup * (0.45 + 0.7 * caps));
        // A softer haze of bubbles stays along the crest between whitecaps.
        foam = crest * max(whitecaps, 0.28 * (1.0 - age) * smoothstep(0.25, 0.6, breakup));
        // Height = crest - 0.6 trough. Across increases inward.
        let e = 0.04;
        let dh = (crest_band(across + e) - crest_band(across - e))
            - 0.6 * (trough_band(across + e) - trough_band(across - e));
        slope = -outward * (dh / (2.0 * e) * 0.05);
    } else {
        // Stern churn: aerated, turbulent water breaking into foam patches.
        let centre = 1.0 - abs(across * 2.0 - 1.0);
        let blobs = noise(world.xz * 0.9 + vec2<f32>(-t * 0.3, t * 0.2));
        crest = smoothstep(0.0, 0.7, centre) * (1.0 - age) * 0.8;
        let churned = breakup * 0.55 + blobs * 0.45 + centre * 0.12;
        foam = smoothstep(0.05, 0.55, centre)
            * smoothstep(max(erosion, 0.42), max(erosion, 0.42) + 0.16, churned)
            * 0.9;
        slope = (vec2<f32>(n1, n2) - 0.5) * 0.14;
    }
    let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    let v = normalize(view_eye(world) - world);
    let reflected = sky_reflection(sky, slope, vec2<f32>(0.0), v);
    let shade = cloud_shadow(clouds, clouds_sampler, world, t, sky.clock.z, sky.sun.xyz);
    let glint = sun_glint(sky, n, v, footprint, shade);
    // Relief: crest faces catch sky light and glints, troughs read darker.
    let lit_face = mix(reflected.color, sky.cloud.rgb, 0.45) + glint;
    let water = mix(reflected.color * 0.4, lit_face, crest / max(crest + trough, 1e-4));
    let relief = (crest * 0.38 + trough * 0.36) * strength;
    let foam_alpha = clamp(foam * strength, 0.0, 1.0);
    let alpha = clamp(foam_alpha + relief * (1.0 - foam_alpha), 0.0, 1.0);
    // Foam is a rough white surface lit like the rest of the scene, including
    // shadows, headlights, scenery lights, fog and the shared tone curve.
    let flags = pbr.material.flags;
    pbr.material.base_color = vec4<f32>(vec3<f32>(0.9), 1.0);
    pbr.material.perceptual_roughness = 1.0;
    pbr.material.metallic = 0.0;
    pbr.N = vec3<f32>(0.0, 1.0, 0.0);
    pbr.world_normal = pbr.N;
    let foam_rgb = post_lighting(pbr, apply_pbr_lighting(pbr)).rgb;
    let rgb = mix(fogged(water, world, pbr.frag_coord.xy, flags), foam_rgb, foam_alpha / max(alpha, 1e-4));
    var out: FragmentOutput;
    out.color = vec4<f32>(rgb, alpha);
    return out;
}
