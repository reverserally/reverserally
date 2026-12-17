#import bevy_pbr::forward_io::{VertexOutput, FragmentOutput}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> ramp: vec4<f32>;

// Height ramp over the game's terrain; display the authoring colours
// independently of lighting, as track_editor::height_color does in 2D.
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let native_height = in.world_position.y * ramp.y;
    let h = clamp(select(0.5, (native_height - ramp.z) * ramp.w, ramp.w > 0.0), 0.0, 1.0);
    let srgb = vec3<f32>(min(2.0 * h, 1.0), min(2.0 * (1.0 - h), 1.0), 0.0);
    let linear = select(srgb / 12.92, pow((srgb + 0.055) / 1.055, vec3<f32>(2.4)), srgb > vec3<f32>(0.04045));
    var out: FragmentOutput;
    out.color = vec4<f32>(linear, ramp.x);
    return out;
}
