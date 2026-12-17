#define_import_path reverserally::water_sky

// Procedural reflections shared by the water plane and car wakes. Nothing here
// renders the scene again: sky and sun/moon glints are analytic and driven by
// the observed weather and displayed simulation clock. Clouds are not
// reflected; their shadows drift over the whole scene instead.

#import bevy_pbr::mesh_view_bindings::view
#ifdef DISTANCE_FOG
#import bevy_pbr::{pbr_functions::apply_fog, mesh_view_bindings::fog}
#endif

struct WaterSky {
    clock: vec4<f32>,
    zenith: vec4<f32>,
    cloud: vec4<f32>,
    shade: vec4<f32>,
    sun: vec4<f32>,
    glint: vec4<f32>,
    light: vec4<f32>,
    glow: vec4<f32>,
    azimuth: vec4<f32>,
}

// Water patterns drift in one fixed direction, in world units per second.
const WIND: vec2<f32> = vec2<f32>(0.8, -0.45);

// Integer-free hashes; stable for world-space coordinates within track bounds.
fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn hash22(p: vec2<f32>) -> vec2<f32> {
    var p3 = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.xx + p3.yz) * p3.zy);
}

// Unlike value noise, gradient noise has no grid-aligned steps.
fn gnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = dot(hash22(i) * 2.0 - 1.0, f);
    let b = dot(hash22(i + vec2<f32>(1.0, 0.0)) * 2.0 - 1.0, f - vec2<f32>(1.0, 0.0));
    let c = dot(hash22(i + vec2<f32>(0.0, 1.0)) * 2.0 - 1.0, f - vec2<f32>(0.0, 1.0));
    let d = dot(hash22(i + vec2<f32>(1.0, 1.0)) * 2.0 - 1.0, f - vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash12(i), hash12(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash12(i + vec2<f32>(0.0, 1.0)), hash12(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
}

// The viewpoint used for reflections. Orthographic racing views have one
// constant view direction, which would reflect a single uniform patch of sky
// and could never show the sun. Their reflections use a virtual eye above the
// view's centre instead, scaled with zoom, so the sun or moon reflects toward
// its own azimuth at a stable place on screen. Perspective views keep the
// real camera position.
fn view_eye(world: vec3<f32>) -> vec3<f32> {
    let camera = view.world_position.xyz;
    if view.clip_from_view[3][3] < 0.5 {
        return camera;
    }
    let forward = -view.world_from_view[2].xyz;
    let down = min(forward.y, -0.05);
    let centre = camera + forward * ((world.y - camera.y) / down);
    let height = 1.6 / max(view.clip_from_view[1][1], 1e-4);
    return vec3<f32>(centre.x, world.y + height, centre.z);
}

// Soft streaks of deeper (negative) and lighter (positive) water, drawn out
// downwind like broad brush strokes. They drift and slowly change shape;
// there are no crest lines. Roughly -0.4..0.4.
fn mottle(p: vec2<f32>, t: f32) -> f32 {
    let along = normalize(WIND);
    let q = vec2<f32>(dot(p, along), dot(p, vec2<f32>(-along.y, along.x))) * vec2<f32>(0.12, 0.24);
    let w = vec2<f32>(
        gnoise(q * 0.5 + vec2<f32>(t * 0.03, 3.1)),
        gnoise(q * 0.5 + vec2<f32>(7.4, -t * 0.025)),
    );
    return gnoise(q + w * 1.5 - vec2<f32>(t * 0.05, 0.0)) * 0.7
        + gnoise(q * 2.1 - w + vec2<f32>(11.3, t * 0.04)) * 0.3;
}

// Slopes are d height / d x and d height / d z.
// Long crossing swells keep the flat plane gently moving.
fn swell_slope(p: vec2<f32>, t: f32, footprint: f32) -> vec2<f32> {
    let ka = vec2<f32>(0.37, 0.16);
    let kb = vec2<f32>(-0.21, 0.43);
    let a = dot(p, ka) - t * 0.9;
    let b = dot(p, kb) + t * 0.7;
    // Long swells fade out before a zoomed-out view packs them into stripes.
    let swell = 0.12 * (1.0 - smoothstep(0.12, 0.4, footprint));
    return ka * (swell * cos(a)) + kb * (swell * cos(b));
}

// Rain impacts: at most one expanding ring per world cell and layer. Centres
// stay inset so rings never cross cell borders. Returns slope xy and
// brightness: the ring crest plus a short splash at the impact point.
// Heavier observed rain fills more cells and adds a second layer.
fn rain_rings(p: vec2<f32>, t: f32, rain: f32, footprint: f32) -> vec3<f32> {
    var result = vec3<f32>(0.0);
    let visible = 1.0 - smoothstep(0.25, 0.6, footprint);
    if visible <= 0.0 {
        return result;
    }
    for (var layer = 0; layer < 2; layer += 1) {
        let offset = vec2<f32>(1.37, 0.71) * f32(layer);
        let density = select(rain * 0.9, (rain - 0.35) * 0.9, layer == 1);
        if density <= 0.0 {
            continue;
        }
        let size = 1.9;
        let cell = floor((p + offset) / size);
        let time = t * (1.15 + hash12(cell + 7.0 + offset) * 0.5) + hash12(cell + 19.0 + offset);
        let epoch = floor(time);
        let age = fract(time);
        let seed = cell + vec2<f32>(epoch * 17.0, epoch * 31.0) + offset * 13.0;
        if hash12(seed + 83.0) >= density {
            continue;
        }
        let centre = (cell + vec2<f32>(0.3) + 0.4 * hash22(seed)) * size - offset;
        let delta = p - centre;
        let distance = length(delta);
        let radius = 0.05 + age * 0.5;
        let width = max(0.045, footprint * 0.7);
        let ring = 1.0 - smoothstep(width * 0.5, width * 1.5, abs(distance - radius));
        let fade = smoothstep(0.0, 0.04, age) * pow(1.0 - age, 1.3) * visible;
        let splash = (1.0 - smoothstep(0.03, 0.06 + footprint, distance))
            * (1.0 - smoothstep(0.0, 0.14, age)) * visible;
        result += vec3<f32>(delta / max(distance, 1e-3) * (ring * fade * 0.16), ring * fade + splash);
    }
    return result;
}

// Reflected sky colour, how overcast the sky is, and brightness from the deep
// zenith (0) to pale sky (1). Facets tilted toward the bright side of the sky
// reflect paler sky and those tilted away the deeper zenith. Long swells
// respond gently; `rings` is the short-scale slope of rain rings and responds
// strongly.
struct Reflection {
    color: vec3<f32>,
    overcast: f32,
    bright: f32,
}

fn sky_reflection(s: WaterSky, swell: vec2<f32>, rings: vec2<f32>, v: vec3<f32>) -> Reflection {
    let slope = swell + rings;
    let flat_ray = reflect(-v, vec3<f32>(0.0, 1.0, 0.0));
    let sun = normalize(s.sun.xz + vec2<f32>(1e-4, 0.0));
    // Facet response, stylised well beyond a true reflection so rings read
    // at racing zoom: tilt toward the sun side and overall steepness.
    let tilt = -dot(swell, sun) * 2.5 - dot(rings, sun) * 12.0 + length(rings) * 2.5;
    let lean = dot(flat_ray.xz, sun);
    let horizon = clamp((1.0 - flat_ray.y) * 1.4 + lean * 0.6 + 0.25 + tilt, 0.0, 1.0);
    // Sunrise and sunset glow stays on the sun's side of the sky.
    let r = reflect(-v, normalize(vec3<f32>(-slope.x, 1.0, -slope.y)));
    let toward = clamp(dot(r.xz, s.azimuth.xy) * 1.5 + 0.35, 0.0, 1.0);
    let deep = s.zenith.rgb * vec3<f32>(0.58, 0.7, 0.9);
    let pale = mix(s.zenith.rgb, s.cloud.rgb, 0.7);
    var sky = mix(deep, pale, horizon);
    sky += s.glow.rgb * ((0.15 + 0.85 * toward * toward) * (0.6 + 0.4 * horizon) * 1.3);
    // Heavy cover reflects its grey underside, paler toward the horizon.
    // Scattered clouds keep the blue sky.
    let overcast = smoothstep(0.45, 0.95, s.clock.z);
    let grey = s.shade.rgb * mix(0.8, 1.15, horizon) + s.glow.rgb * (0.3 * toward);
    return Reflection(mix(sky, grey, overcast), overcast, mix(horizon, 0.6 + 0.4 * horizon, overcast));
}

// Sun or moon on the water: a broad sheen toward its reflection. Cloud
// shadows (`shade`) hide it.
fn sun_glint(
    s: WaterSky,
    n: vec3<f32>,
    v: vec3<f32>,
    footprint: f32,
    shade: f32,
) -> vec3<f32> {
    if s.sun.w <= 0.0 {
        return vec3<f32>(0.0);
    }
    let h = normalize(s.sun.xyz + v);
    // Distant views average many swells per pixel: broaden the sharp lobe
    // there instead of letting regular swells band inside the highlight.
    let far = smoothstep(0.08, 0.3, footprint);
    let smooth_n = normalize(mix(n, vec3<f32>(0.0, 1.0, 0.0), far * 0.7));
    let nh = max(dot(smooth_n, h), 0.0);
    let sheen = pow(nh, 24.0) * 0.14 + pow(nh, mix(260.0, 60.0, far)) * mix(0.45, 0.2, far);
    return s.glint.rgb * (s.sun.w * (1.0 - shade)) * sheen;
}

// Gentle pinpoint twinkles of wavelets facing the light, each glowing up and
// fading within about a second. `density` is the share of wavelets lit;
// sparkles near its threshold fade in instead of being cut.
fn twinkles(p: vec2<f32>, t: f32, density: f32, footprint: f32) -> f32 {
    let size = 0.55;
    var lit = 0.0;
    for (var layer = 0; layer < 2; layer += 1) {
        let k = f32(layer);
        let q = p / size + vec2<f32>(0.5, 0.31) * k;
        let cell = floor(q);
        let time = t * (0.7 + 0.6 * hash12(cell + 4.3 + k * 3.0)) + hash12(cell + 1.7 + k * 9.0);
        let epoch = floor(time);
        let age = fract(time);
        let seed = cell + vec2<f32>(epoch * 7.0, epoch * 23.0) + k * 41.0;
        let chance = clamp((density - hash12(seed)) / 0.08, 0.0, 1.0);
        if chance <= 0.0 {
            continue;
        }
        let d = (q - cell - vec2<f32>(0.25) - 0.5 * hash22(seed + 3.0)) * size;
        let bell = sin(3.14159 * age);
        let flash = bell * bell;
        // Mostly dim glints with the odd brighter one.
        let h = hash12(seed + 8.0);
        let radius = (0.06 + 0.07 * h) * (0.6 + 0.4 * flash);
        let aa = footprint * 0.6;
        let spot = 1.0 - smoothstep(radius - aa * 0.5, radius + aa, length(d));
        lit = max(lit, spot * flash * chance * (0.3 + 0.7 * h * h * h));
    }
    return lit;
}

// Sun or moon bridge: the glitter path from the light's reflection to the
// viewer, below the screen centre for orthographic views. Brightness follows
// the wavelet tilt needed to mirror the light into the eye: little near the
// reflection, where twinkles crowd into a bright pool, more toward the viewer,
// where they thin out along a narrow path. Sparse, dimmer twinkles cover the
// rest of the sunlit water, which the path often misses. Swells make the path
// waver and rougher streaks of water glitter more. Cloud shadows (`shade`)
// hide it.
fn sun_bridge(
    s: WaterSky,
    p: vec2<f32>,
    swell: vec2<f32>,
    v: vec3<f32>,
    t: f32,
    footprint: f32,
    shade: f32,
    rough: f32,
) -> vec3<f32> {
    if s.sun.w <= 0.0 {
        return vec3<f32>(0.0);
    }
    // Wavelet slope that mirrors the light into the eye, on top of the swell.
    let h = normalize(s.sun.xyz + v);
    let need = -h.xz / h.y - swell * 0.4;
    let along = normalize(s.sun.xz + vec2<f32>(1e-4, 0.0));
    // Along the path, scaled by the slope needed directly below the eye
    // (tangent of half the light's zenith angle): 0 at the reflection, -1 there.
    let below = length(s.sun.xz) / (1.0 + max(s.sun.y, 0.0));
    let u = dot(need, along) / max(below, 0.05);
    let near = exp(-u * u * 3.0);
    let across = dot(need, vec2<f32>(-along.y, along.x)) / (0.035 * (1.0 + near));
    let path = smoothstep(-1.4, -0.6, u) * exp(-max(u, 0.0) * max(u, 0.0) * 2.0)
        * exp(-across * across);
    let density = max(path * (0.5 + 0.5 * near) * 0.9, 0.03) * rough;
    // Twinkles go before they would shimmer below a pixel; the soft glow of
    // the path stays.
    let sharp = 1.0 - smoothstep(0.2, 0.4, footprint);
    let sparkle = twinkles(p, t, density, footprint) * sharp * mix(0.85, 1.0, path);
    let glow = path * (0.09 + 0.3 * near * near) * (0.6 + 0.4 * rough);
    return s.glint.rgb * (s.sun.w * (1.0 - shade)) * (glow + sparkle);
}

// Reflections are composed after the shared tone curve, like the background
// clear colour; apply the same distance fog to them.
fn fogged(color: vec3<f32>, world: vec3<f32>, frag_coord: vec2<f32>, flags: u32) -> vec3<f32> {
#ifdef DISTANCE_FOG
    if (flags & (1u << 8u)) != 0u {
        return apply_fog(fog, vec4<f32>(color, 1.0), world, view.world_position.xyz, frag_coord).rgb;
    }
#endif
    return color;
}
