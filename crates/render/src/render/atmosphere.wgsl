#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

struct CarMask {
    cells: array<vec4<u32>, 16>,
    rects: array<vec4<f32>, 32>,
}

struct Atmosphere {
    world_from_clip: mat4x4<f32>,
    light_from_world: mat4x4<f32>,
    light: vec4<f32>,
    solar: vec4<f32>,
    clip_from_world: mat4x4<f32>,
    lake: vec4<f32>,
    origins: array<vec4<f32>, 24>,
    directions: array<vec4<f32>, 24>,
    masks: array<vec4<u32>, 16>,
    cars: CarMask,
    view_direction: vec4<f32>,
    traffic: vec4<f32>,
    climate: vec4<f32>,
    focus: vec4<f32>,
    lens: vec4<f32>,
    tone: vec4<f32>,
    sun_glare: u32,
    lens_flare: u32,
    light_streaks: u32,
    occlusion: u32,
    water_reflections: u32,
    ground_mist: u32,
    particles: u32,
    heat_haze: u32,
    lightning: u32,
    tilt_shift: u32,
    depth_of_field: u32,
    motion_blur: u32,
    sharpen: u32,
    film_grain: u32,
    wet_reflections: u32,
    grade: u32,
    vignette: u32,
    enabled: u32,
}

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@group(0) @binding(2) var<uniform> air: Atmosphere;

// Protect the car both as a light source and as a recipient of streaks
// from other lights. Allow for the gather footprint, then feather the edge.
fn flare_weight(uv: vec2<f32>) -> f32 {
    let cell = min(vec2<u32>(uv * 32.0), vec2<u32>(31u));
    let row = cell.y + 32u;
    var remaining = air.cars.cells[cell.x / 4u][cell.x % 4u] & air.cars.cells[row / 4u][row % 4u];
    var weight = 1.0;
    while remaining != 0u {
        let i = firstTrailingBit(remaining);
        remaining &= remaining - 1u;
        let rect = air.cars.rects[i];
        let outside = max(rect.xy - uv, uv - rect.zw) * vec2<f32>(textureDimensions(scene));
        weight = min(weight, smoothstep(2.0, 6.0, max(outside.x, outside.y)));
    }
    return weight;
}

fn highlight(uv: vec2<f32>) -> vec3<f32> {
    let c = textureSampleLevel(scene, linear_sampler, uv, 0.0).rgb;
    let peak = max(max(c.r, c.g), c.b);
    return c * smoothstep(0.32 + 0.16 * air.tone.x, 0.9, peak);
}

fn highlights(uv: vec2<f32>) -> vec3<f32> {
    // Four bilinear reads cover the 4x4 footprint before downsampling.
    let d = 1.0 / vec2<f32>(textureDimensions(scene));
    return 0.25 * (highlight(uv + d) + highlight(uv - d)
        + highlight(uv + vec2<f32>(d.x, -d.y))
        + highlight(uv + vec2<f32>(-d.x, d.y)));
}

#ifdef COMPOSITE
@group(0) @binding(3) var scatter: texture_2d<f32>;
@group(0) @binding(5) var surface_map: texture_2d<f32>;
@group(0) @binding(6) var defocus_map: texture_2d<f32>;
@group(0) @binding(7) var streak_map: texture_2d<f32>;
@group(0) @binding(8) var road_map: texture_2d<f32>;
#ifdef MULTISAMPLED
@group(0) @binding(4) var depth: texture_depth_multisampled_2d;
#else
@group(0) @binding(4) var depth: texture_depth_2d;
#endif
#else
#ifdef MULTISAMPLED
@group(0) @binding(3) var depth: texture_depth_multisampled_2d;
#else
@group(0) @binding(3) var depth: texture_depth_2d;
#endif
@group(0) @binding(4) var sun_map: texture_depth_2d_array;

// Integrate the last few metres of air above the visible surface. A ray
// through the near plane works for both orthographic and perspective views.
// The single world-anchored sun cascade is orthographic too, so take steps
// directly in shadow space. Reverse Z has greater values nearer the light.
fn sunlight(in: FullscreenVertexOutput) -> f32 {
    let pixel = vec2<i32>(in.uv * vec2<f32>(textureDimensions(depth)));
    let d = textureLoad(depth, pixel, 0);
    if d <= 0.0 { return 0.0; }
    let xy = in.uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let far = air.world_from_clip * vec4<f32>(xy, d, 1.0);
    let near = air.world_from_clip * vec4<f32>(xy, 1.0, 1.0);
    let surface = far.xyz / far.w;
    let ray = near.xyz / near.w - surface;
    let span = min(1.0, 15.0 / max(length(ray), 0.001));
    let start = (air.light_from_world * vec4<f32>(surface, 1.0)).xyz;
    let delta = (air.light_from_world * vec4<f32>(ray * span / 24.0, 0.0)).xyz;
    let size = vec2<f32>(textureDimensions(sun_map));
    // Static interleaved gradient noise breaks up bands without temporal history.
    let noise = fract(52.982 * fract(dot(in.position.xy, vec2<f32>(0.06711, 0.00584))));
    var lit = 0.0;
    for (var i = 0; i < 24; i++) {
        let p = start + delta * (f32(i) + noise);
        let texel = (p.xy * vec2<f32>(0.5, -0.5) + 0.5) * size;
        let blocker = textureLoad(sun_map, vec2<i32>(clamp(texel, vec2<f32>(0.0), size - 1.0)), 0, 0);
        lit += select(0.0, 1.0, p.z >= blocker);
    }
    return lit / 24.0;
}

@fragment
fn gather_light(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    var glow = vec3<f32>(0.0);
    if air.light.w > 0.0 {
        glow = highlights(in.uv);
    } else if air.light_streaks != 0u {
        glow = highlights(in.uv) * flare_weight(in.uv);
    }
    var sun = 0.0;
    if air.light.x > 0.0 { sun = sunlight(in); }
    return vec4<f32>(glow, sun);
}
#endif
#ifdef COMPOSITE
@fragment
fn flare_source(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(highlights(in.uv) * flare_weight(in.uv), 0.0);
}

fn sample_air(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(scatter, linear_sampler, uv, 0.0);
}

// Bilinear taps approximate an eight-texel-wide kernel. Keep the shafts
// sharper than the glow. Both filters run at 1/16 the scene's pixel count.
@fragment
fn blur(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let d = 1.0 / vec2<f32>(textureDimensions(scatter));
    let uv = in.uv;
    var glow = vec3<f32>(0.0);
    var sun = 0.0;
    for (var y = -1; y <= 1; y += 2) {
        for (var x = -1; x <= 1; x += 2) {
            let delta = vec2<f32>(f32(x), f32(y)) * d;
            let inner = sample_air(uv + delta * 0.55);
            sun += 0.25 * inner.a;
            if air.light.w > 0.0 || air.light_streaks != 0u {
                glow += inner.rgb * 0.1024
                    + sample_air(uv + delta * vec2<f32>(0.55, 2.45)).rgb * 0.0576
                    + sample_air(uv + delta * vec2<f32>(2.45, 0.55)).rgb * 0.0576
                    + sample_air(uv + delta * 2.45).rgb * 0.0324;
            }
        }
    }
    return vec4<f32>(glow, sun);
}

// Sample the blurred highlights at their own resolution. Square-root
// encoding retains faint streaks in the reused eight-bit gather texture.
@fragment
fn streaks(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(scene));
    var streak = vec3<f32>(0.0);
    for (var i = 1; i <= 12; i++) {
        let t = f32(i) / 12.0;
        let dx = vec2<f32>((0.005 + 0.082 * t * t) * size.y / size.x, 0.0);
        let strip = sample_air(in.uv + dx).rgb + sample_air(in.uv - dx).rgb;
        streak += strip * (1.0 - t * 0.74);
    }
    // Night already admits dimmer highlights. Keep their streaks faint.
    return vec4<f32>(sqrt(streak * 0.012), 1.0);
}

// Soft aperture ghosts straddle the optical centre. Radii are in units
// of image height, so they stay circular on ultrawide displays.
fn ghost(p: vec2<f32>, radius: f32) -> f32 {
    let v = abs(p);
    let r = max(v.x, dot(v, vec2<f32>(0.5, 0.866))) / radius;
    return (1.0 - smoothstep(0.86, 1.05, r)) * (0.36 + r * r);
}

fn flare(p: vec2<f32>, axis: vec2<f32>) -> vec3<f32> {
    let amber = vec3<f32>(1.0, 0.48, 0.16);
    let mint = vec3<f32>(0.20, 0.84, 0.69);
    let blue = vec3<f32>(0.24, 0.49, 1.0);
    let delta = p - axis;
    let r = length(delta);
    let arc = exp(-abs(r - 0.43) * 86.0);
    let streak = exp(-abs(delta.x) * 31.0 - abs(delta.y + 0.13) * 6.0);
    return amber * (0.045 * arc + 0.12 * streak + 0.072 * ghost(p - axis * 0.67, 0.042)
            + 0.061 * ghost(p + axis * 0.56, 0.074))
        + mint * (0.064 * ghost(p - axis * 0.39, 0.025) + 0.048 * ghost(p + axis * 0.84, 0.126))
        + blue * (0.10 * ghost(p + axis * 0.29, 0.017) + 0.041 * ghost(p + axis * 0.91, 0.09));
}

fn unproject(uv: vec2<f32>, z: f32) -> vec3<f32> {
    let point = air.world_from_clip * vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), z, 1.0);
    return point.xyz / max(point.w, 0.000001);
}

fn depth_sample(uv: vec2<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(depth));
    let px = clamp(uv * size, vec2<f32>(0.0), size - 1.0);
    let z = textureLoad(depth, vec2<i32>(px), 0);
    return vec3<f32>((floor(px) + 0.5) / size, z);
}

fn surface_at(uv: vec2<f32>) -> vec3<f32> {
    let sample = depth_sample(uv);
    return unproject(sample.xy, sample.z);
}

fn horizon(uv: vec2<f32>, p: vec3<f32>, eye: vec3<f32>) -> f32 {
    let d = surface_at(uv) - p;
    let dist = max(length(d), 0.0001);
    return dot(d, eye) / dist * (1.0 - smoothstep(0.65, 3.5, dist));
}

// Opposite horizons cancel on a slope. Cap the support in world units so
// that a nearby roof doesn't cast a dark outline on the distant road.
fn occlusion(uv: vec2<f32>, p: vec3<f32>, size: vec2<f32>) -> f32 {
    let eye = normalize(unproject(uv, 1.0) - p);
    let pixel = length(unproject(uv + vec2<f32>(1.0 / size.x, 0.0), 1.0) - unproject(uv, 1.0));
    let radius = clamp(0.58 / max(pixel, 0.0001), 2.0, 15.0);
    var shade = 0.0;
    for (var i = 0; i < 10; i++) {
        let a = f32(i) * 1.88496 + 0.27 * f32(i / 5);
        let direction = vec2<f32>(cos(a), sin(a));
        let offset = direction * (radius * (0.25 + 0.75 * f32(i / 5))) / size;
        let h = horizon(uv + offset, p, eye) + horizon(uv - offset, p, eye);
        shade += max(h - 0.065, 0.0);
    }
    return min(0.50, 0.114 * shade);
}

fn project(world: vec3<f32>) -> vec2<f32> {
    let clip = air.clip_from_world * vec4<f32>(world, 1.0);
    return clip.xy / max(clip.w, 0.000001) * vec2<f32>(0.5, -0.5) + 0.5;
}

// Standing water is translucent. Its opaque depth is the submerged terrain.
// Intersect the camera ray with the same horizontal plane as the water mesh,
// then walk the reflected ray through the depth buffer to the first bank.
fn shoreline(uv: vec2<f32>, bed: vec3<f32>, color: vec3<f32>) -> vec3<f32> {
    let level = air.lake.y;
    if bed.y >= level - 0.015 || air.lake.x <= 0.0 { return color; }
    let eye = normalize(unproject(uv, 1.0) - bed);
    if eye.y < 0.035 { return color; }
    let p = bed + eye * ((level - bed.y) / eye.y);
    if any(abs(p.xz - vec2<f32>(0.5, -0.5) * air.lake.x) > vec2<f32>(air.lake.x * 0.5)) {
        return color;
    }
    let wave = 0.023 * sin(dot(p.xz, vec2<f32>(1.4, 4.7)) + air.lake.z * 2.6)
        + 0.014 * sin(dot(p.xz, vec2<f32>(4.8, -8.7)) - air.lake.z * 3.9);
    let ray = reflect(-eye, normalize(vec3<f32>(wave, 1.0, 0.47 * wave)));
    let hit = reflection_hit(p, ray, 30);
    if hit.w <= 0.0 { return color; }
    let shore = textureSampleLevel(scene, linear_sampler, hit.xy, 0.0).rgb;
    return mix(color, shore * vec3<f32>(0.74, 0.88, 0.96), hit.w * 0.78);
}

// Screen UV, distance along the reflected ray and confidence. Rough
// pavement only picks up nearby objects, so it can stop earlier than water.
fn reflection_hit(p: vec3<f32>, ray: vec3<f32>, steps: i32) -> vec4<f32> {
    let level = p.y;
    var last = 0.04;
    for (var i = 1; i <= steps; i++) {
        var t = 0.09 + f32(i * i) * 0.036;
        let q = p + ray * t;
        var hit = project(q);
        let edge = min(hit, 1.0 - hit);
        if any(edge <= vec2<f32>(0.0)) { break; }
        if surface_at(hit).y > q.y {
            for (var j = 0; j < 4; j++) {
                let mid = 0.5 * (last + t);
                let check = p + ray * mid;
                if surface_at(project(check)).y > check.y { t = mid; }
                else { last = mid; }
            }
            hit = project(p + ray * t);
            let mismatch = abs(surface_at(hit).y - level - t * ray.y);
            let weight = smoothstep(0.0, 0.045, min(edge.x, edge.y)) * (1.0 - smoothstep(0.9, 4.2, mismatch));
            return vec4<f32>(hit, t, weight * (1.0 - 0.015 * t));
        }
        last = t;
    }
    return vec4<f32>(0.0);
}

fn wet_coverage(alpha: f32) -> f32 {
    return select(0.0, clamp((1.0 - alpha) / 0.7, 0.0, 1.0), alpha > 0.27 && alpha < 0.995);
}

// Trace once per 2x2 block. Broaden the reflected source along the
// viewing direction, keeping nearby contact reflections more distinct.
@fragment
fn wet_road(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(scene));
    let uv = (floor(in.position.xy) * 2.0 + 0.5) / size;
    let p = surface_at(uv);
    let slope = cross(dpdx(p), dpdy(p));
    let alpha = textureLoad(scene, vec2<i32>(uv * size), 0).a;
    if wet_coverage(alpha) == 0.0 || p.y < air.lake.y - 0.015 { return vec4<f32>(0.0); }
    var normal = vec3<f32>(0.0, 1.0, 0.0);
    if abs(slope.y) > 0.92 * length(slope) {
        normal = normalize(slope) * sign(slope.y);
    }
    let eye = normalize(unproject(uv, 1.0) - p);
    let ray = reflect(-eye, normal);
    if ray.y <= 0.04 { return vec4<f32>(0.0); }
    let hit = reflection_hit(p, ray, 20);
    if hit.w <= 0.0 { return vec4<f32>(0.0); }
    let reach = smoothstep(0.05, 0.25, hit.z) * (1.0 - smoothstep(5.0, 14.0, hit.z));
    let grazing = 1.0 - clamp(dot(eye, normal), 0.0, 1.0);
    let weight = hit.w * reach * (0.095 + 0.24 * grazing * grazing);
    let spread = clamp(distance(uv, hit.xy) * 0.10, 0.002, 0.014);
    let dy = vec2<f32>(0.0, spread);
    let dx = vec2<f32>(0.3 * spread * size.y / size.x, 0.0);
    let sum = 0.30 * textureSampleLevel(scene, linear_sampler, hit.xy, 0.0).rgb
        + 0.20 * (textureSampleLevel(scene, linear_sampler, hit.xy + dy, 0.0).rgb
                + textureSampleLevel(scene, linear_sampler, hit.xy - dy, 0.0).rgb)
        + 0.15 * (textureSampleLevel(scene, linear_sampler, hit.xy + dx, 0.0).rgb
                + textureSampleLevel(scene, linear_sampler, hit.xy - dx, 0.0).rgb);
    // Premultiply so the blur fades to the road finish at a missed ray.
    return vec4<f32>(sum * vec3<f32>(0.86, 0.93, 1.0), 1.0) * weight;
}

// Integrate only the slice of the camera ray that crosses the local
// light volume. Starting on the visible surface masks intervening objects.
fn car_light(uv: vec2<f32>, p: vec3<f32>) -> vec3<f32> {
    let eye = normalize(unproject(uv, 1.0) - p);
    var result = vec3<f32>(0.0);
    // Intersect the column and row masks packed by traffic::project.
    // Visit the surviving cars in the original order, including overlaps.
    let cell = min(vec2<u32>(uv * 32.0), vec2<u32>(31u));
    let row = cell.y + 32u;
    var remaining = air.masks[cell.x / 4u][cell.x % 4u] & air.masks[row / 4u][row % 4u];
    while remaining != 0u {
        let i = firstTrailingBit(remaining);
        remaining &= remaining - 1u;
        let fwd = air.directions[i].xyz;
        let side = normalize(vec3<f32>(fwd.z, 0.0, -fwd.x));
        let beam = p - air.origins[i].xyz - fwd * 1.65 - vec3<f32>(0.0, 0.28, 0.0);
        let across = dot(beam, side);
        let along = dot(beam, fwd);
        if abs(across) < 6.0 && along > -8.0 && along < 23.0 {
            var scatter = 0.0;
            for (var j = 0; j < 12; j++) {
                let s = beam + eye * (0.25 + 0.5 * f32(j));
                let t = dot(s, fwd);
                let radius = 0.15 + max(t, 0.0) * 0.23;
                let cross_section = vec2<f32>(abs(dot(s, side)) - 0.67, s.y - fwd.y * t + 0.11 * t);
                scatter += (1.0 - smoothstep(0.20, 1.0, length(cross_section) / radius))
                    * smoothstep(0.0, 0.35, t) * (1.0 - smoothstep(1.0, 17.0, t)) / (1.0 + max(t, 0.0) * 0.64);
            }
            result += vec3<f32>(1.0, 0.88, 0.62) * scatter * air.traffic.y
                * (0.115 + air.traffic.z * 0.10 + air.traffic.w * 0.18);
        }
    }
    return result;
}

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.11369, 0.13787));
    q += dot(q, q.yzx + 19.19);
    return fract((q.x + q.y) * q.z);
}

fn mist_noise(p: vec2<f32>) -> f32 {
    let b = floor(p);
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(p));
    return mix(mix(hash(b), hash(b + vec2<f32>(1.0, 0.0)), f.x),
        mix(hash(b + vec2<f32>(0.0, 1.0)), hash(b + 1.0), f.x), f.y);
}

// Two wind-driven sheets of particles in world space. Discard points
// behind the first surface rather than sticking them to passing cars.
fn flecks(p: vec3<f32>, eye: vec3<f32>, height: f32, scale: f32) -> f32 {
    let distance = (height - p.y) / max(0.12, eye.y);
    let pt = (p.xz + eye.xz * distance) * scale;
    let t = air.lake.z;
    let grid = pt + vec2<f32>(-0.42, 0.16) * t;
    let cell = floor(grid);
    let seed = hash(cell);
    if hash(cell + 53.0) < 0.5 { return 0.0; }
    let drift = vec2<f32>(sin(seed * 27.1 + t), cos(t * 1.28 + seed * 32.6));
    let delta = fract(grid) - 0.21 - vec2<f32>(seed, hash(cell + 17.1)) * 0.58 - drift * 0.12;
    let r = length(delta) / (0.007 + 0.018 * seed);
    let sparkle = (0.58 + 0.42 * sin(t * 1.6 + seed * 48.0)) * smoothstep(0.0, 0.55, distance);
    return (exp(-r * r) + 0.13 * exp(-r * r * 0.12)) * sparkle;
}

// Keep the depth used for bilateral upsampling finite in the half-float map.
fn surface_depth(world: vec3<f32>) -> f32 {
    return clamp(dot(world - air.focus.xyz, air.view_direction.xyz), -8192.0, 8192.0);
}

// Anchor each half-resolution texel to an actual full-resolution depth
// sample. This mapping also covers the last row/column of odd-sized views.
@fragment
fn surface_effects(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(scene));
    let uv = (floor(in.position.xy) * 2.0 + 0.5) / size;
    // Clear reverse-Z has no surface. Unprojecting it would sample mist
    // noise at effectively infinite coordinates in perspective views.
    let sample = depth_sample(uv);
    if sample.z <= 0.0 { return vec4<f32>(0.0, 0.0, 8192.0, 1.0); }
    let world = unproject(sample.xy, sample.z);
    var shade = 0.0;
    if air.occlusion != 0u { shade = occlusion(uv, world, size); }
    var mist = 0.0;
    if air.ground_mist != 0u {
        let wind = air.lake.z * vec2<f32>(0.75, -0.22);
        let xz = world.xz - wind;
        let billow = mist_noise(xz * 0.11) + 0.49 * mist_noise((xz - wind) * 0.24)
            + 0.15 * mist_noise(xz * 0.72);
        mist = (1.0 - smoothstep(1.2, 8.0, world.y - air.lake.w)) * smoothstep(0.42, 1.18, billow);
    }
    return vec4<f32>(shade, mist, surface_depth(world), 1.0);
}

// Joint bilateral upsampling. Reject samples on the wrong side of an
// edge. A thin object with no matching samples keeps its unshaded colour.
fn surface_filter(pixel: vec2<f32>, world: vec3<f32>, height: f32) -> vec2<f32> {
    let at = (pixel - 0.5) * 0.5;
    let base = vec2<i32>(at);
    let hi = vec2<i32>(textureDimensions(surface_map)) - 1;
    let a = textureLoad(surface_map, base, 0);
    let b = textureLoad(surface_map, min(base + vec2<i32>(1, 0), hi), 0);
    let c = textureLoad(surface_map, min(base + vec2<i32>(0, 1), hi), 0);
    let d = textureLoad(surface_map, min(base + vec2<i32>(1, 1), hi), 0);
    let f = fract(at);
    let bilinear = vec4<f32>(1.0-f.x, f.x, 1.0-f.x, f.x) * vec4<f32>(1.0-f.y, 1.0-f.y, f.y, f.y);
    let z = surface_depth(world);
    // Include half-float rounding error far from the focus point.
    let tolerance = max(max(0.1, abs(z) * 0.0005), 4.0 * length(air.world_from_clip[1].xyz) / height);
    let dz = abs(vec4<f32>(a.z, b.z, c.z, d.z) - z) / tolerance;
    let weights = bilinear * (1.0 - smoothstep(vec4<f32>(1.0), vec4<f32>(3.0), dz));
    let sum = a.xy * weights.x + b.xy * weights.y + c.xy * weights.z + d.xy * weights.w;
    return sum / max(dot(weights, vec4<f32>(1.0)), 0.05);
}

fn focus_radius(uv: vec2<f32>, world: vec3<f32>, height: f32) -> f32 {
    var radius = 0.0;
    if air.tilt_shift != 0u {
        let offset = uv - air.lens.xy;
        radius = 0.0072 * smoothstep(0.10, 0.52, abs(offset.y + 0.09 * offset.x));
    }
    if air.depth_of_field != 0u {
        // A plane through the car stays in focus across the lens. Widen
        // the depth range when the camera frames the whole circuit.
        let start = max(2.5, 0.09 * air.focus.w);
        let end = max(18.0, 0.50 * air.focus.w);
        radius = max(radius, 0.0055 * smoothstep(start, end, abs(surface_depth(world))));
    }
    return radius * height;
}

// Shared half-resolution golden-angle disk. The radius stays in full
// scene pixels so both lens controls keep the same apparent strength.
@fragment
fn aperture(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(scene));
    let uv = in.uv;
    let radius = focus_radius(uv, surface_at(uv), size.y);
    var sum = textureSampleLevel(scene, linear_sampler, uv, 0.0).rgb;
    if radius < 0.4 { return vec4<f32>(sum, 1.0); }
    var dir = vec2<f32>(1.0, 0.0);
    for (var i = 1; i <= 12; i++) {
        dir = vec2<f32>(-0.73737 * dir.x - 0.67549 * dir.y, 0.67549 * dir.x - 0.73737 * dir.y);
        let point = uv + dir * (radius * sqrt(f32(i) / 12.0)) / size;
        sum += textureSampleLevel(scene, linear_sampler, point, 0.0).rgb;
    }
    return vec4<f32>(sum / 13.0, 1.0);
}

@fragment
fn composite(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let src = textureLoad(scene, vec2<i32>(in.position.xy), 0);
    let uv = in.uv;
    var filtered = vec4<f32>(0.0);
    if any(air.light != vec4<f32>(0.0)) { filtered = sample_air(uv); }
    let size = vec2<f32>(textureDimensions(scene));
    let aspect = vec2<f32>(size.x / size.y, 1.0);
    var color = src.rgb;
    let sample = depth_sample(uv);
    let world = unproject(sample.xy, sample.z);
    if air.heat_haze != 0u && air.climate.x > 0.0 {
        let t = air.lake.z;
        let shimmer = mist_noise(world.xz * vec2<f32>(1.1, 1.9) - vec2<f32>(t * 0.86, t * 1.35));
        let hot = air.climate.x * (1.0 - air.tone.y) * (1.0 - air.climate.z);
        let low = 1.0 - smoothstep(1.8, 6.2, world.y - air.lake.w);
        let shift = vec2<f32>(0.56, 1.0) * (shimmer - 0.5) * 0.0015 * hot * low;
        color = textureSampleLevel(scene, linear_sampler, uv + shift, 0.0).rgb;
    }
    if air.motion_blur != 0u {
        let fade = smoothstep(2.1, 4.5, distance(world, air.focus.xyz));
        let delta = air.lens.zw * fade / aspect;
        var sum = vec3<f32>(0.0);
        for (var i = 1; i <= 3; i++) {
            let dx = delta * (f32(i) / 3.0);
            sum += textureSampleLevel(scene, linear_sampler, uv + dx, 0.0).rgb;
            sum += textureSampleLevel(scene, linear_sampler, uv - dx, 0.0).rgb;
        }
        color = mix(color, sum / 6.0, 0.60 * smoothstep(0.0, 1.0, length(delta * size)));
    }
    if air.tilt_shift != 0u || air.depth_of_field != 0u {
        // Full-resolution focus protects the car silhouette and sharp band.
        let radius = focus_radius(uv, world, size.y);
        let blurred = textureSampleLevel(defocus_map, linear_sampler, uv, 0.0).rgb;
        color = mix(color, blurred, smoothstep(0.4, 1.5, radius));
    }
    if air.wet_reflections != 0u && wet_coverage(src.a) > 0.0 && world.y >= air.lake.y - 0.015 {
        let point = (floor(in.position.xy) * 0.5 + 0.5) / vec2<f32>(textureDimensions(road_map));
        let stretch = vec2<f32>(0.0, 0.003);
        let reflected = 0.5 * textureSampleLevel(road_map, linear_sampler, point, 0.0)
            + 0.25 * (textureSampleLevel(road_map, linear_sampler, point + stretch, 0.0)
                    + textureSampleLevel(road_map, linear_sampler, point - stretch, 0.0));
        color += wet_coverage(src.a) * (reflected.rgb - color * reflected.a);
    }
    if air.water_reflections != 0u {
        color = shoreline(uv, world, color);
    }
    var surface = vec2<f32>(0.0);
    if sample.z > 0.0 && (air.occlusion != 0u || air.ground_mist != 0u) {
        surface = surface_filter(in.position.xy, world, size.y);
        color *= 1.0 - surface.x;
    }
    if air.traffic.x > 0.0 {
        color += car_light(uv, world) * (1.0 - color);
    }
    if air.ground_mist != 0u {
        let tint = mix(vec3<f32>(0.13, 0.17, 0.24), vec3<f32>(0.86, 0.90, 0.94), air.tone.x);
        color = mix(color, tint, surface.y * (0.042 + 0.076 * air.tone.y + 0.12 * air.traffic.w));
    }
    if air.particles != 0u && air.climate.x > 0.0 {
        let to_eye = normalize(unproject(uv, 1.0) - world);
        let dust = flecks(world, to_eye, air.lake.w + 2.4, 0.36) + flecks(world, to_eye, air.lake.w + 5.2, 0.25);
        color += vec3<f32>(1.0, 0.85, 0.49) * dust * 0.40 * air.climate.x * (1.0 - color);
    }
    if air.lightning != 0u && air.climate.w > 0.0 {
        let flash = air.climate.w * (1.0 - 0.62 * uv.y);
        color += (1.0 - color) * (0.24 + color * 0.78) * flash * vec3<f32>(0.67, 0.81, 1.0);
    }
    if air.sharpen != 0u {
        let dx = vec2<f32>(1.0 / size.x, 0.0);
        let dy = vec2<f32>(0.0, 1.0 / size.y);
        let surround = (textureSampleLevel(scene, linear_sampler, uv - dx, 0.0).rgb
            + textureSampleLevel(scene, linear_sampler, uv + dx, 0.0).rgb
            + textureSampleLevel(scene, linear_sampler, uv - dy, 0.0).rgb
            + textureSampleLevel(scene, linear_sampler, uv + dy, 0.0).rgb) * 0.25;
        let detail = clamp(src.rgb - surround, vec3<f32>(-0.075), vec3<f32>(0.075));
        color = max(vec3<f32>(0.0), color + 0.64 * detail);
    }
    if air.grade != 0u {
        // Cool the shade and warm the highlights, with less contrast at night.
        let luma = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
        let tone = smoothstep(0.015, 0.55, luma);
        let warmth = 0.35 + air.tone.y * 0.65;
        if air.grade == 1u {
            color = mix(vec3<f32>(luma), color, 1.055);
            color *= mix(vec3<f32>(0.85, 0.96, 1.10), vec3<f32>(1.13, 1.04, 0.91), tone);
            color *= 1.0 + 0.12 * warmth * tone - 0.18 * air.tone.x * (1.0 - tone);
            color += vec3<f32>(0.001, 0.003, 0.007) * (1.0 - tone);
        } else if air.grade == 2u {
            color = mix(vec3<f32>(luma), color, 1.32) * (0.92 + 0.22 * tone);
        } else if air.grade == 3u {
            color = color * vec3<f32>(1.19, 1.02, 0.79) + vec3<f32>(0.012, 0.004, 0.001);
        } else {
            color = mix(vec3<f32>(luma), color, 0.69) * vec3<f32>(1.04, 0.94, 0.74)
                + vec3<f32>(0.018, 0.016, 0.022);
        }
    }
    if air.light.w > 0.0 {
        // Preserve the source colour in bright areas, spreading the glow
        // mostly to their darker surroundings.
        color += filtered.rgb * mix(0.49, 0.195, air.tone.x) * (1.0 - max(color, vec3<f32>(0.0)));
    }
    // Keep contrast between shafts and occluded air even looking down,
    // where the sun direction is always outside the viewing hemisphere.
    let beam = filtered.a * filtered.a * (0.50 + 0.62 * air.tone.z);
    color += air.light.rgb * beam * (1.0 - color);
    if air.sun_glare != 0u && air.solar.z > 0.0 {
        let r = length((uv - air.solar.xy) * aspect);
        let veil = 0.24 * exp(-r * 3.8) + 1.65 * exp(-r * 13.0);
        color += (1.0 - color) * vec3<f32>(1.0, 0.65, 0.33) * air.solar.z * veil;
    }
    if air.lens_flare != 0u && air.solar.z > 0.0 {
        color += flare((uv - 0.5) * aspect, (air.solar.xy - 0.5) * aspect) * air.solar.z * (1.0 - color);
    }
    if air.light_streaks != 0u {
        let streak = textureSampleLevel(streak_map, linear_sampler, uv, 0.0).rgb;
        color += streak * streak * vec3<f32>(0.55, 0.8, 1.0) * (1.0 - color) * flare_weight(uv);
    }
    if air.vignette != 0u {
        let q = uv * 2.0 - 1.0;
        color *= 1.0 - 0.24 * smoothstep(0.18, 1.95, dot(q, q));
    }
    if air.film_grain != 0u {
        let noise = hash(in.position.xy + floor(air.lake.z * 24.0) % 512.0) - 0.5;
        color += noise * 0.105 * sqrt(max(vec3<f32>(0.0), color * (1.0 - color)));
    }
    return vec4<f32>(color, select(src.a, 1.0, air.wet_reflections != 0u));
}
#endif
