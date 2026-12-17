#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import reverserally::cloud_shadow::cloud_shadow

struct Shadows {
    world_from_clip: mat4x4<f32>,
    // x: presentation seconds; y: observed cloud cover; z: darkening under a
    // cloud.
    clock: vec4<f32>,
    // Direction toward the sun or moon.
    sun: vec4<f32>,
}

#ifdef MULTISAMPLED
@group(0) @binding(0) var depth: texture_depth_multisampled_2d;
#else
@group(0) @binding(0) var depth: texture_depth_2d;
#endif
@group(0) @binding(1) var<uniform> shadows: Shadows;
@group(0) @binding(2) var pattern: texture_2d<f32>;
@group(0) @binding(3) var pattern_sampler: sampler;

// The output multiplies the resolved scene. Sunlit pixels and the background
// are discarded instead of multiplied by 1, which saves their blend.
@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let d = textureLoad(depth, vec2<i32>(in.position.xy), 0);
    // Reverse depth: the cleared background has no surface to shade.
    if d <= 0.0 {
        discard;
    }
    let clip = vec4<f32>(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0, d, 1.0);
    let world = shadows.world_from_clip * clip;
    let shade = cloud_shadow(
        pattern,
        pattern_sampler,
        world.xyz / world.w,
        shadows.clock.x,
        shadows.clock.y,
        shadows.sun.xyz,
    );
    if shade <= 0.0 {
        discard;
    }
    return vec4<f32>(vec3<f32>(1.0 - shadows.clock.z * shade), 1.0);
}
