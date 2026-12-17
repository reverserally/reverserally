#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import bevy_render::view::View
#import reverserally::cloud_shadow::{CLOUD_DRIFT, CLOUD_TILE}
#import reverserally::water_sky::{hash12, hash22}

struct OpenSky {
    top: vec4<f32>,
    bottom: vec4<f32>,
    glow: vec4<f32>,
    cloud: vec4<f32>,
    conditions: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> sky: OpenSky;
@group(0) @binding(2) var pattern: texture_2d<f32>;
@group(0) @binding(3) var pattern_sampler: sampler;

fn layer(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(pattern, pattern_sampler, uv, 0.0).r;
}

// One fixed point per selected cell, with a soft core at any display scale.
fn stars(position: vec2<f32>) -> f32 {
    let grid = position * 21.0;
    let seed = hash22(floor(grid) + 71.2);
    let offset = fract(grid) - (0.12 + seed * 0.76);
    let distance = length(offset) * min(38.0, view.viewport.w / 21.0);
    let intensity = hash12(floor(grid) - 13.7);
    return (1.0 - smoothstep(0.0, 1.45, distance)) * smoothstep(0.71, 1.0, intensity);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    // All four sides of a track can show sky, including below the near wall.
    // Keep an unbroken gradient even when every camera ray is parallel.
    let aspect = view.viewport.z / view.viewport.w;
    let p = (in.uv - 0.5) * vec2<f32>(aspect, 1.0);
    let right = normalize(view.world_from_view[0].xz);
    let down = vec2<f32>(-right.y, right.x);
    let position = right * p.x + down * p.y;
    let sun = vec2<f32>(0.57 * dot(right, sky.conditions.xy), -0.57);
    let delta = p - sun;
    let warmth = exp2(-3.2 * dot(delta, delta));
    var color = mix(sky.top.rgb, sky.bottom.rgb, 1.0 - pow(1.0 - in.uv.y, 1.5));
    color += sky.glow.rgb * warmth;

    let cover = sky.conditions.w;
    var cloud = 0.0;
    if cover > 0.0 {
        // Sample the shadow texture at three sizes. Move the entire formation
        // downwind, keeping the fine edges attached to the larger shapes.
        let uv = (position * 300.0 - CLOUD_DRIFT * sky.conditions.z) / CLOUD_TILE + 0.37;
        let n = 0.63 * layer(uv) + 0.24 * layer(uv * 2.0 + 0.53) + 0.13 * layer(uv * 5.0);
        let edge = mix(0.72, 0.33, cover);
        cloud = smoothstep(edge - 0.05, edge + 0.05, n) * smoothstep(0.0, 0.3, cover);
        // Relief remains visible under full cover, even with no gaps.
        let light = mix(0.49, 1.08, smoothstep(0.36, 0.64, n)) + 0.2 * warmth;
        let tint = sky.cloud.rgb * light + sky.glow.rgb * warmth * 0.32;
        color = mix(color, tint, cloud * sky.cloud.w * 0.38);
    }
    if sky.top.w > 0.0 {
        color += vec3<f32>(0.42, 0.54, 0.7) * (stars(position) * sky.top.w * (1.0 - cloud));
    }
    // Break up 8-bit gradient bands without flicker on a still camera.
    let dither = (hash12(in.position.xy) - 0.5) / 128.0;
    return vec4<f32>(color + dither * sqrt(color), 1.0);
}
