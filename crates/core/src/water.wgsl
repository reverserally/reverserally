#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::apply_pbr_lighting,
}
#import reverserally::paint_tonemapping::post_lighting
#import reverserally::water_sky::{
    WaterSky, view_eye, noise, mottle, swell_slope, rain_rings, sky_reflection, sun_bridge, fogged,
}
#import reverserally::cloud_shadow::cloud_shadow

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> sky: WaterSky;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var heights: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var heights_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var<uniform> ground: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var clouds: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var clouds_sampler: sampler;

// Ground at or just under the water level is dry, as in physics and the wake
// effects (`water_effects::Surface::wet`). GR2 tracks can author land exactly
// at the level; drawing water there would z-fight with the coplanar terrain.
const DRY_MARGIN: f32 = 0.015;

// Water depth above the terrain, from the heights shared with car lighting.
fn depth_at(world: vec3<f32>) -> f32 {
    let uv = clamp((vec2<f32>(world.x, -world.z) - ground.zw) / ground.x, vec2<f32>(0.0), vec2<f32>(1.0));
    let size = vec2<f32>(textureDimensions(heights));
    let packed = textureSampleLevel(heights, heights_sampler, (uv * (size - 1.0) + 0.5) / size, 0.0).rg;
    return ground.y - dot(packed, vec2<f32>(256.0, 1.0)) * (18.0 * 255.0 / 65535.0);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, front);
    let world = in.world_position.xyz;
    let p = world.xz;
    let t = sky.clock.x;
    let footprint = max(length(fwidth(p)), 1e-4);
    let swell = swell_slope(p, t, footprint);
    var ring = vec3<f32>(0.0);
    if sky.clock.y > 0.0 {
        ring = rain_rings(p, t, sky.clock.y, footprint);
    }
    let slope = swell + ring.xy;
    let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    pbr.N = n;
    // Painterly streaks of deeper and lighter water, fading out where a whole
    // track fills the view.
    let m = mottle(p, t) * (1.0 - 0.8 * smoothstep(0.18, 0.45, footprint));
    let dark = smoothstep(0.04, 0.22, -m);
    let light = smoothstep(0.06, 0.24, m);

    // Authored palette body, lit and fogged like the rest of the scene.
    // Shallows are clearer and turn turquoise toward the shore; deep water is
    // darker, more saturated and more opaque.
    let depth = depth_at(world);
    let shallow = 1.0 - smoothstep(0.0, 1.1, depth);
    let body = pbr.material.base_color;
    let deep_tint = body.rgb * vec3<f32>(0.7, 0.78, 0.92);
    let shore_tint = body.rgb * vec3<f32>(0.95, 1.1, 1.05) + vec3<f32>(0.0, 0.09, 0.07);
    var tint = mix(deep_tint, shore_tint, shallow);
    tint *= 1.0 - 0.3 * dark;
    tint += vec3<f32>(0.01, 0.04, 0.06) * light;
    pbr.material.base_color = vec4<f32>(tint, body.a);
    let lit = post_lighting(pbr, apply_pbr_lighting(pbr)).rgb;
    let body_alpha = mix(min(body.a + 0.1, 0.95), body.a * 0.62, shallow);

    // Fake sky and sun/moon reflections; no scene is rendered again.
    let v = normalize(view_eye(world) - world);
    let reflected = sky_reflection(sky, swell, ring.xy, v);
    // The reflection is a layer over the translucent body. Under clear sky the
    // body colour dominates; overcast skies and grazing perspective views
    // approach a mirror, and deeper streaks reflect less.
    let fresnel = pow(1.0 - clamp(dot(n, pbr.V), 0.0, 1.0), 4.0);
    let mirror = clamp(
        0.1 + 0.25 * reflected.bright + 0.4 * reflected.overcast + 0.45 * fresnel - 0.08 * dark,
        0.0,
        0.9,
    );
    let flags = pbr.material.flags;
    let under = body_alpha * (1.0 - mirror);
    var alpha = mirror + under;
    var rgb = (fogged(reflected.color, world, pbr.frag_coord.xy, flags) * mirror + lit * under) / alpha;
    // Sun or moon bridge; rain breaks it up and cloud shadows hide it. The
    // shadows themselves darken the water with the rest of the scene.
    let rough = (0.7 + 0.6 * light - 0.3 * dark) * (1.0 - 0.5 * sky.clock.y);
    let shade = cloud_shadow(clouds, clouds_sampler, world, t, sky.clock.z, sky.sun.xyz);
    let bridge = sun_bridge(sky, p, swell, v, t, footprint, shade, rough);
    let shine = fogged(bridge, world, pbr.frag_coord.xy, flags);
    rgb += shine;
    // Rain rings and splashes catch sky light along their crests.
    rgb += sky.cloud.rgb * (ring.z * 0.32);
    // A thin, broken lapping edge where the water meets a sloping shore.
    // Flat films of shallow water have no shoreline gradient and stay clear.
    let reach = 0.05 + 0.04 * sin(t * 1.3 + dot(p, vec2<f32>(0.31, 0.23)));
    let shore = smoothstep(0.02, 0.08, length(vec2<f32>(dpdx(depth), dpdy(depth))) / footprint);
    let lap = (1.0 - smoothstep(reach * 0.4, reach, depth)) * shore
        * smoothstep(0.4, 0.75, noise(p * 2.2 + vec2<f32>(t * 0.25, -t * 0.15)))
        * (1.0 - smoothstep(0.2, 0.5, footprint));
    rgb = mix(rgb, fogged(sky.light.rgb * 0.9, world, pbr.frag_coord.xy, flags), lap * 0.5);
    alpha += dot(shine, vec3<f32>(0.33)) + ring.z * 0.15 + lap * 0.4;
    // Discard last so the derivatives above stay in uniform control flow.
    if depth < DRY_MARGIN {
        discard;
    }
    var out: FragmentOutput;
    out.color = vec4<f32>(rgb, clamp(alpha, 0.0, 0.97));
    return out;
}
