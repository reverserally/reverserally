#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings::lights,
}
#import reverserally::light_fade
#ifdef GROUND_CLASSIC
#ifdef DISTANCE_FOG
#import bevy_pbr::{pbr_functions::apply_fog, mesh_view_bindings, pbr_types}
#endif
#endif

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> detail: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var surface: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var surface_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var paint: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var<uniform> paint_colors: array<vec4<f32>, 6>;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var skids: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var ground_shadows: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var ground_shadow_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(108) var extra_paint: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(109) var scenery_lightmap: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(110) var<uniform> scenery_light: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(111) var paint_delta: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(112) var<uniform> wetness: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(113) var water_cells: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(114) var water_material: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(115) var<uniform> water_grid: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(116) var pattern_material: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(117) var pattern_palette: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(118) var<uniform> pattern_ramps: array<vec4<f32>, 48>;

@group(#{MATERIAL_BIND_GROUP}) @binding(119) var<uniform> atmosphere: vec4<f32>;

fn water_deficit(index: u32) -> f32 {
    let threshold = textureLoad(water_cells, vec2<i32>(i32(index % 256u), i32(index / 256u)), 0).r;
    return clamp(threshold - wetness.y, 0.0, min(wetness.x, wetness.z));
}
// Share the drying atlas' pavement test with the wet finish. A material's
// palette colour (or the tyre marks on top of it) cannot identify a road.
struct GroundWater {
    amount: f32,
    paved: bool,
}

fn local_wetness(position: vec3<f32>, normal: vec3<f32>) -> GroundWater {
    if water_grid.w < 0.0 { return GroundWater(select(0.0, wetness.x, normal.y > 0.4), true); }
    let ambient = GroundWater(wetness.x, false);
    if wetness.w == 0.0 || wetness.x == 0.0 || water_grid.w == 0.0 { return ambient; }
    let uv = (vec2<f32>(position.x, -position.z) - water_grid.xy) / water_grid.z;
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) { return ambient; }
    let size = vec2<i32>(textureDimensions(water_material));
    let material = u32(round(textureLoad(water_material, clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - 1), 0).r * 255.0));
    if !((material >= 1u && material <= 7u) || (material >= 28u && material <= 39u)) { return ambient; }
    let side = u32(abs(water_grid.w));
    let p = clamp(uv * f32(side) - 0.5, vec2<f32>(0.0), vec2<f32>(f32(side - 1u)));
    let a = vec2<u32>(floor(p));
    let b = min(a + 1u, vec2<u32>(side - 1u));
    let f = fract(p);
    let offset = u32(wetness.w) - 1u;
    let deficit = mix(mix(water_deficit(offset + a.y * side + a.x), water_deficit(offset + a.y * side + b.x), f.x),
        mix(water_deficit(offset + b.y * side + a.x), water_deficit(offset + b.y * side + b.x), f.x), f.y);
    return GroundWater(clamp(wetness.x - deficit, 0.0, wetness.x), true);
}

#ifdef GROUND_DETAILED
struct GroundSample {
    color: vec3<f32>,
    grass: f32,
    unpainted: f32,
}

fn cubic_weights(f: f32) -> vec4<f32> {
    let f2 = f * f;
    let f3 = f2 * f;
    return vec4<f32>((1.0-f)*(1.0-f)*(1.0-f),
        3.0*f3 - 6.0*f2 + 4.0, -3.0*f3 + 3.0*f2 + 3.0*f + 1.0, f3) / 6.0;
}

// A cubic B-spline is four bilinear samples rather than sixteen point samples.
// Explicit footprint LOD keeps the shifted sampling coordinates out of derivatives.
fn bicubic(tex: texture_2d<f32>, uv: vec2<f32>, lod: f32) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(tex, 0)) / exp2(lod);
    let p = uv * size - 0.5;
    let w = cubic_weights(fract(p.x));
    let h = cubic_weights(fract(p.y));
    let left = w.x + w.y;
    let right = w.z + w.w;
    let top = h.x + h.y;
    let bottom = h.z + h.w;
    let p0 = (floor(p) - 0.5 + vec2<f32>(w.y / left, h.y / top)) / size;
    let p1 = (floor(p) + 1.5 + vec2<f32>(w.w / right, h.w / bottom)) / size;
    return textureSampleLevel(tex, surface_sampler, p0, lod) * left * top
        + textureSampleLevel(tex, surface_sampler, vec2<f32>(p1.x, p0.y), lod) * right * top
        + textureSampleLevel(tex, surface_sampler, vec2<f32>(p0.x, p1.y), lod) * left * bottom
        + textureSampleLevel(tex, surface_sampler, p1, lod) * right * bottom;
}

fn ground_sample(uv: vec2<f32>, source: vec3<f32>, footprint: f32, water: f32, pixel: vec2<f32>) -> GroundSample {
#ifndef GROUND_NEAREST
    if detail.x == 0.0 { return GroundSample(source, 0.0, 0.0); }
#endif
    let texels = footprint / detail.z;
#ifdef GROUND_NEAREST
    let lod = 0.0;
#else
    let lod = clamp(log2(max(texels, 1.0)), 0.0, 9.0);
#endif
#ifdef GROUND_UPSCALED
#ifdef GROUND_NEAREST
    let high_lod = 0.0;
#else
    let high_lod = clamp(log2(max(texels * detail.w, 1.0)), 0.0, 11.0);
#endif
    let base = textureSampleLevel(surface, surface_sampler, uv, high_lod);
#else
#ifdef GROUND_NEAREST
    let base = textureSampleLevel(surface, surface_sampler, uv, 0.0);
#else
#ifdef GROUND_CLASSIC
    let filtered = textureSampleLevel(surface, surface_sampler, uv, lod);
    let point_weight = 0.8 * (1.0 - smoothstep(0.8, 1.8, texels));
    var base = filtered;
    if point_weight > 0.0 {
        let source_size = vec2<i32>(textureDimensions(surface));
        let point = textureLoad(surface, clamp(vec2<i32>(uv * vec2<f32>(source_size)), vec2<i32>(0), source_size - 1), 0);
        base = mix(filtered, point, point_weight);
    }
#else
    let base = bicubic(surface, uv, lod);
#endif
#endif
#endif
    var albedo = base.rgb;
#ifdef GROUND_CLASSIC
    // Stationary raster dithering, independent of simulation RNG. The material
    // pattern follows the landmap; fine rounding stays one display pixel wide.
    let pattern_weight = 1.0 - smoothstep(0.8, 2.0, texels);
    if pattern_weight > 0.0 {
        let size = vec2<f32>(textureDimensions(pattern_material));
        let cell = clamp(vec2<i32>(uv * size), vec2<i32>(0), vec2<i32>(size) - 1);
        let pattern = textureLoad(pattern_material, cell, 0);
        // Ground filled beneath paint blends its neighbours and has no ramp of
        // its own; applying the paint ramp would tint partially covered edges.
        let resolved = pattern_weight * (1.0 - pattern.g);
        if resolved > 0.0 {
            let id = min(u32(round(pattern.r * 255.0)), 47u);
            let ramp = pattern_ramps[id];
            let random = hash(floor(pixel));
            let offset = select(random * 1.5 - 0.25, random * 3.0 - 1.0, id >= 40u);
            let index = clamp(i32(floor(ramp.w + offset)), 0, 255);
            let shade = textureLoad(pattern_palette, vec2<i32>(index, 0), 0).rgb;
            let variation = select(vec3<f32>(1.0), clamp(shade / max(ramp.rgb, vec3<f32>(0.000001)), vec3<f32>(0.0), vec3<f32>(4.0)), ramp.rgb > vec3<f32>(0.000001));
            let contrast = select(0.75, 0.5, id >= 40u);
            albedo *= mix(vec3<f32>(1.0), variation, contrast * resolved);
        }
    }
#endif
    // Native tyre marks have their own premultiplied color/coverage field.
    // A single bilinear footprint preserves their width; mips retain coverage
    // at a distance. They never pass through the broad ground-color filter.
    // A water film reduces the contrast of existing rubber as well as the
    // native simulation reducing new deposits. Keep dry marks unchanged.
    let tyre = textureSampleLevel(skids, surface_sampler, uv, lod) * ((1.0 - water) * (1.0 - water));
    let ground = albedo * (1.0 - tyre.a) + tyre.rgb;
#ifdef GROUND_UPSCALED
    let change = (textureSampleLevel(paint_delta, surface_sampler, uv, lod) * 255.0 - 128.0) / 127.0;
    var marks = clamp(textureSampleLevel(paint, surface_sampler, uv, high_lod) + change, vec4<f32>(0.0), vec4<f32>(1.0));
#else
#ifdef GROUND_NEAREST
    var marks = textureSampleLevel(paint, surface_sampler, uv, 0.0);
#else
#ifdef GROUND_CLASSIC
    // A single bilinear footprint keeps Classic markings at their authored
    // width; the broader B-spline widens and softens them into a halo.
    var marks = textureSampleLevel(paint, surface_sampler, uv, lod);
#else
    var marks = max(bicubic(paint, uv, lod), vec4<f32>(0.0));
#endif
#endif
#endif
    var extra = vec2<f32>(0.0);
#ifdef GROUND_EXTRA_PAINT
    extra = max(bicubic(extra_paint, uv, lod).xy, vec2<f32>(0.0));
    marks.x = max(marks.x - extra.x - extra.y, 0.0);
#endif
    let coverage = min(dot(marks, vec4<f32>(1.0)) + extra.x + extra.y, 1.0);
    // Reconstruct smooth paint contours close up; retain averaged coverage in
    // the distance, where sharpening would cause thin markings to flicker.
#ifdef GROUND_NEAREST
    let near = 0.0;
#else
#ifdef GROUND_UPSCALED
    let near = 0.0;
#else
    let near = 1.0 - smoothstep(0.5, 1.5, texels);
#endif
#endif
#ifdef GROUND_CLASSIC
    // Bilinear coverage crosses 0.4 a tenth of a cell outside straight edges.
    // Isolated cells keep their area and one-cell diagonals stay connected.
    // The contour spans about one display pixel.
    let threshold = 0.4;
    let aa = clamp(0.5 * fwidth(coverage), 0.01, 0.35);
#else
    let threshold = 0.30;
    let aa = clamp(texels * 0.45, 0.025, 0.15);
#endif
    let opacity = mix(coverage, smoothstep(threshold - aa, threshold + aa, coverage), near);
    let weights = mix(marks, marks * marks * marks, near);
    let extra_weights = mix(extra, extra * extra * extra, near);
    let painted = (paint_colors[0].rgb * weights.x + paint_colors[1].rgb * weights.y
        + paint_colors[2].rgb * weights.z + paint_colors[3].rgb * weights.w
        + paint_colors[4].rgb * extra_weights.x + paint_colors[5].rgb * extra_weights.y)
        / max(dot(weights, vec4<f32>(1.0)) + extra_weights.x + extra_weights.y, 0.000001);
    return GroundSample(mix(ground, painted, opacity), base.a, 1.0 - opacity);
}

#endif

// Stable world-space value noise: no temporal noise, image upscaling or extra
// geometry. Analytic derivatives provide inexpensive small-scale normal detail.
fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let du = 6.0 * f * (1.0 - f);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return vec3<f32>(mix(mix(a,b,u.x), mix(c,d,u.x), u.y),
        mix(b-a, d-c, u.y)*du.x, mix(c-a, d-b, u.x)*du.y);
}

// A drop can land anywhere in its cell. Its crest plus filter width reaches
// less than half a cell, so only the four cells around the nearest corner
// can contribute. Evaluate the same impact on both sides of each boundary.
fn rain_impacts(position: vec2<f32>, seconds: f32, footprint: f32) -> f32 {
    let p = position * 1.55;
    let first = floor(p - 0.5);
    let width = clamp(footprint * 0.86, 0.025, 0.09);
    var brightness = 0.0;
    for (var i = 0; i < 4; i++) {
        let id = first + vec2<f32>(f32(i & 1), f32(i >> 1u));
        let rate = 1.2 + 0.6 * hash(id + 31.7);
        let time = seconds * rate + hash(id + 7.13);
        // A fresh centre and size for each impact. Smaller drops fade sooner,
        // leaving irregular gaps between rings even in steady rain.
        let seed = fract(vec3<f32>(id, floor(time)) * vec3<f32>(0.117, 0.281, 0.134));
        let v = seed + dot(seed, seed.yzx + 31.32);
        let drop = fract((v.xxy + v.yzz) * v.zyx);
        let age = fract(time) / (0.38 + 0.50 * drop.z);
        if age >= 1.0 { continue; }
        let r = distance(p - id, drop.xy);
        let radius = (0.17 + 0.15 * drop.z) * sqrt(age);
        let ring = 1.0 - smoothstep(0.0, width, abs(r - radius));
        let burst = 1.0 - smoothstep(0.0, width + 0.04, r + age * 0.38);
        brightness += 0.19 * ring * (1.0 - age) + burst * 0.82;
    }
    return min(brightness, 1.0) * (1.0 - smoothstep(0.11, 0.3, footprint));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, front);
    let road = local_wetness(in.world_position.xyz, pbr.N);
    let water = road.amount;
    var color = pbr.material.base_color.rgb;
    var modulation = 1.0;
    var normal_detail = vec3<f32>(0.0);
#ifdef GROUND_DETAILED
    let p = in.world_position.xz;
    let footprint = max(length(dpdx(p)), length(dpdy(p)));
    // Fade the enhancement out in the original distant view; fade individual
    // frequencies before they become subpixel so movement does not shimmer.
    let close = (1.0 - smoothstep(0.25, 0.65, footprint)) * detail.x;
    let fine = 1.0 - smoothstep(0.04, 0.14, footprint);
    let sample = ground_sample(in.uv, pbr.material.base_color.rgb, footprint, water, pbr.frag_coord.xy);
    color = sample.color;
#ifndef GROUND_CLASSIC
#ifndef GROUND_NEAREST
    let broad = noise(p * 0.3);
    let grain = noise(p * 8.0);
    let middle = noise(p * 2.0 + broad.x * 0.3);
    let grain_strength = mix(0.35, 1.0, sample.grass) * sample.unpainted;
    modulation = 1.0 + close * grain_strength * ((broad.x - 0.5) * 0.10
        + (middle.x - 0.5) * 0.10 + (grain.x - 0.5) * 0.22 * fine);
    normal_detail = vec3<f32>(grain.y, 0.0, grain.z) * (0.025 * close * fine * grain_strength);
#endif
#endif
#endif
#ifdef GROUND_CLASSIC
    // Palette entries are display colours. Illuminate a neutral diffuse
    // receiver, then apply the palette after the photographic tone curve so
    // shadows, night lighting and headlights cannot wash out the shade ramps.
    let palette_color = color;
    color = vec3<f32>(0.18);
#endif
    // The imported palette contains display shades. Dark shades lose most of
    // their useful range when treated as PBR reflectance. Give them headroom
    // for slope lighting without lifting black or bleaching painted markings.
    // Lift dark asphalt while keeping the dirt/grass mid-tones restrained.
    // Every segment increases: neighboring palette shades retain their order.
    // Scale by the peak channel to preserve hue, black and bright paint.
    let peak = max(color.r, max(color.g, color.b));
    var tone = peak;
#ifndef GROUND_CLASSIC
    if peak < 0.04 {
        tone = peak * 3.8;
    } else if peak < 0.18 {
        tone = mix(0.152, 0.21, (peak - 0.04) / 0.14);
    } else if peak < 0.4 {
        tone = mix(0.21, 0.4, (peak - 0.18) / 0.22);
    }
#endif
    // Amplify broad hill shading relative to a level surface under the same
    // sun. Use the heightfield normal, before grain, and keep the response
    // monotonic and bounded so steep banks retain detail. Flat ground stays
    // neutral; camera position and shadow-map quality cannot change this cue.
    var relief = 1.0;
    if lights.n_directional_lights > 0u {
        let sun = lights.directional_lights[0].direction_to_light;
        relief = clamp(1.0 + 0.75 * (dot(pbr.N, sun) - sun.y), 0.75, 1.15);
    }
    if water_grid.w >= 0.0 {
        pbr.material.base_color = vec4<f32>(color * (tone / max(peak, 0.000001)) * relief * modulation, 1.0);
    }
#ifdef GROUND_SIMPLE_SHADOWS
    pbr.material.base_color *= vec4<f32>(vec3<f32>(1.0 - textureSample(ground_shadows, ground_shadow_sampler, in.uv).r), 1.0);
#endif
    pbr.N = normalize(pbr.N + normal_detail);
    // Y enables the cached field; the recorded dusk/dawn strength is per mesh.
    let scenery_fade = scenery_light.y * light_fade::strength(in.instance_index);
    if scenery_fade > 0.0 {
        // One bilinear sample of all stand/window pools, independent of their
        // count. The static map follows terrain UV and preserves paint/tyre detail.
        var irradiance = vec4<f32>(in.uv.x, 0.0, 0.0, in.uv.y);
        var surface_color = color;
        if scenery_light.z == 0.0 {
            irradiance = textureSampleLevel(scenery_lightmap, ground_shadow_sampler, in.uv, 0.0);
            surface_color *= (tone / max(peak, 0.000001)) * modulation;
        } else {
#ifdef VERTEX_UVS_B
            irradiance.g = in.uv_b.x;
            irradiance.b = in.uv_b.y;
#endif
        }
        pbr.material.emissive = vec4<f32>(surface_color
            * (vec3<f32>(3600.0, 3420.0, 3060.0) * irradiance.r
                + vec3<f32>(600.0, 411.0, 189.0) * irradiance.g
                + vec3<f32>(360.0, 460.0, 600.0) * irradiance.b
                + vec3<f32>(3600.0, 2054.0, 530.0) * irradiance.a)
            * scenery_fade, 1.0);
    }
    // Emphasize the measured traffic deficit for readability at race-camera
    // distance. This presentation curve never changes grip or stored water.
    // A fully developed line approaches the dry palette without exceeding it.
    let line = clamp((wetness.x - water) / max(wetness.z, 0.000001), 0.0, 1.0);
    let visible_water = max(0.0, water - 0.5 * line);
    pbr.material.base_color = vec4<f32>(pbr.material.base_color.rgb * (1.0 - 0.35 * visible_water), pbr.material.base_color.a);
    pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.42, visible_water);
    // A continuous film follows the actual drying line. Keep direct
    // specular highlights broad and let grazing views catch more sky.
    var film = 0.0;
    var reflected_light = vec3<f32>(0.0);
    if atmosphere.x > 0.0 && visible_water > 0.0 && road.paved && pbr.N.y > 0.4 {
        film = smoothstep(0.0, 0.85, visible_water);
        pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.34, film);
        pbr.material.reflectance = mix(pbr.material.reflectance, vec3<f32>(0.42), film);
        let view_ray = reflect(-pbr.V, pbr.N);
        reflected_light = mix(vec3<f32>(0.014, 0.028, 0.052), vec3<f32>(0.12, 0.16, 0.21), atmosphere.w);
        if lights.n_directional_lights > 0u {
            let sun = lights.directional_lights[0].direction_to_light;
            let sun_path = pow(max(dot(view_ray, sun), 0.0), 18.0);
            reflected_light += vec3<f32>(0.18, 0.135, 0.09) * sun_path * atmosphere.w;
        }
        if scenery_fade > 0.0 && scenery_light.z == 0.0 {
            let shift = vec2<f32>(view_ray.x, -view_ray.z) * (2.0 / water_grid.z);
            let pools = 0.5 * textureSampleLevel(scenery_lightmap, ground_shadow_sampler, in.uv + shift, 0.0)
                + 0.3 * textureSampleLevel(scenery_lightmap, ground_shadow_sampler, in.uv + 2.0 * shift, 0.0)
                + 0.2 * textureSampleLevel(scenery_lightmap, ground_shadow_sampler, in.uv + 3.0 * shift, 0.0);
            reflected_light += 0.12 * scenery_fade * (vec3<f32>(1.0, 0.79, 0.55) * (pools.r + pools.g + pools.a)
                + vec3<f32>(0.48, 0.73, 1.0) * pools.b);
        }
    }
    var out: FragmentOutput;
#ifdef GROUND_CLASSIC
#ifdef DISTANCE_FOG
    let textured_fog = (pbr.material.flags & pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT) != 0u;
    pbr.material.flags &= ~pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
#endif
#endif
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
#ifdef GROUND_CLASSIC
    // Clear-noon response of the neutral receiver. Other light levels, colour,
    // shadows and wetness remain in the illumination response.
    out.color = vec4<f32>(out.color.rgb * palette_color / 0.46, out.color.a);
#ifdef DISTANCE_FOG
    if textured_fog {
        out.color = apply_fog(mesh_view_bindings::fog, out.color, pbr.world_position.xyz,
            mesh_view_bindings::view.world_position.xyz, pbr.frag_coord.xy);
    }
#endif
#endif
    if film > 0.0 {
        let grazing = 1.0 - clamp(dot(pbr.V, pbr.N), 0.0, 1.0);
        let sheen = film * (0.045 + 0.125 * grazing * grazing);
        // The camera restores opacity after reading coverage. Preserve
        // full-resolution road edges even when the reflection is blurred.
        out.color = vec4<f32>(mix(out.color.rgb, reflected_light, sheen), 1.0 - 0.7 * film);
    }
    let footprint_m = length(fwidth(in.world_position.xz));
    if atmosphere.y > 0.0 && pbr.N.y > 0.65 && footprint_m < 0.30 {
        let drops = rain_impacts(in.world_position.xz, atmosphere.z, footprint_m) * atmosphere.y;
        out.color = vec4<f32>(out.color.rgb + (1.0 - out.color.rgb) * vec3<f32>(0.66, 0.85, 1.0) * drops, out.color.a);
    }
    return out;
}
