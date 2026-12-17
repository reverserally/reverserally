#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var scene_sampler: sampler;
@group(0) @binding(2) var<uniform> lens: vec4<f32>;

fn hash(p: vec2<f32>) -> vec3<f32> {
    var v = fract(vec3<f32>(p.x, p.y, p.x) * vec3<f32>(0.1031, 0.1030, 0.0973));
    v += dot(v, v.yxz + 33.33);
    return fract((v.xxy + v.yzz) * v.zyx);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let resolution = vec2<f32>(textureDimensions(scene));
    // Size the water in pixels, independently of the viewport aspect ratio.
    let cell_size = resolution.y / 16.0;
    let pixel = in.uv * resolution;
    let cell = floor(pixel / cell_size);
    var color = textureSampleLevel(scene, scene_sampler, in.uv, 0.0);
    // Drops only slide vertically. The previous row covers smears crossing a
    // cell boundary, so each pixel evaluates at most two candidate droplets.
    for (var row = 0; row < 2; row++) {
        let id = cell - vec2<f32>(0.0, f32(row));
        let random = hash(id);
        if random.x > 0.16 + lens.y * 0.54 { continue; }
        let cycle = floor(lens.x / (7.0 + random.y * 11.0) + random.z);
        let shape = hash(id + cycle * vec2<f32>(17.13, 9.71));
        let age = fract(lens.x / (7.0 + random.y * 11.0) + random.z);
        let fade = smoothstep(0.0, 0.04, age) * (1.0 - smoothstep(0.82, 1.0, age));
        // Keep the full smear inside its column and below the birth row's top.
        // Only downward crossings then need the previous-row candidate.
        let center = (id + vec2<f32>(0.29 + shape.x * 0.42,
            0.36 + shape.y * 0.28 + age * age * age * 0.55)) * cell_size;
        let size = cell_size * vec2<f32>(0.10 + shape.z * 0.08, 0.18 + shape.z * 0.14);
        let q = (pixel - center) / size;
        // A bent, uneven outline stretches into a thin trailing end. Feather
        // the whole boundary rather than drawing a circular rim or highlight.
        let bend = sin(q.y * 3.4 + shape.x * 6.28) * 0.22 + q.y * (shape.y - 0.5) * 0.5;
        let width = 0.72 + 0.18 * sin(q.y * 5.0 + shape.y * 6.28) + q.y * 0.16;
        let r = length(vec2<f32>((q.x + bend) / width, q.y));
        if r >= 1.0 { continue; }
        let coverage = (1.0 - smoothstep(0.25, 1.0, r)) * fade * (0.8 + lens.y * 0.15);
        // Blur the scene through the water, with a small uneven displacement.
        // All nine taps sample scene colour; there is no simulated lighting.
        let offset = vec2<f32>(bend, q.y * 0.25) * size.x * 0.4;
        let blur = cell_size * (0.08 + shape.z * 0.04);
        var water = vec3<f32>(0.0);
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let weight = f32(select(1, 2, x == 0) * select(1, 2, y == 0));
                let uv = clamp(in.uv + (offset + vec2<f32>(f32(x), f32(y)) * blur) / resolution,
                    vec2<f32>(0.0), vec2<f32>(1.0));
                water += textureSampleLevel(scene, scene_sampler, uv, 0.0).rgb * weight;
            }
        }
        water /= 16.0;
        color = vec4<f32>(mix(color.rgb, water, coverage), color.a);
    }
    return color;
}
