#define_import_path reverserally::cloud_shadow

// Soft cloud shadows, shared by the scene-wide shadow pass and the water,
// whose sun bridge they hide. Large, evenly dark patches with long smooth
// edges drift with the wind. They are projected along the sun or moon from a
// cloud layer above the track, so raised surfaces and the ground below them
// agree. Observed cloud cover sets how much ground they cover. Returns 0 in
// sunlight and 1 under a cloud.
//
// The cloud shapes come from a tiling noise texture made once at startup
// (`cloud_shadows::pattern`), so each pixel costs one filtered lookup.

// World units per second, in the same direction as the water's wind.
const CLOUD_DRIFT: vec2<f32> = vec2<f32>(4.0, -2.25);
const CLOUD_LAYER: f32 = 80.0;
// World units covered by one tile of the pattern texture.
const CLOUD_TILE: f32 = 1440.0;

fn cloud_shadow(
    pattern: texture_2d<f32>,
    pattern_sampler: sampler,
    world: vec3<f32>,
    t: f32,
    cover: f32,
    sun: vec3<f32>,
) -> f32 {
    if cover <= 0.02 {
        return 0.0;
    }
    let lift = (CLOUD_LAYER - world.y) / max(sun.y, 0.2);
    let uv = (world.xz + sun.xz * lift - CLOUD_DRIFT * t) / CLOUD_TILE;
    let n = textureSampleLevel(pattern, pattern_sampler, uv, 0.0).r * 2.0 - 1.0;
    let edge = (0.5 - cover) * 0.7;
    let x = clamp((n - edge + 0.09) / 0.18, 0.0, 1.0);
    return x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
}
