#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
}

struct HumanCars { positions: array<vec4<f32>, 24>, slot_count: u32 }
struct Clearance { car: vec4<f32>, cars: HumanCars, right: vec4<f32>, up: vec4<f32>, stream: vec4<f32> }
#ifdef CLOUD_SPRITES
#import bevy_pbr::mesh_functions::get_tag
struct Sprite { color: vec4<f32>, parameters: vec4<f32> }
struct SpriteFrame { clearance: Clearance, slots: array<Sprite, 512> }
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<storage, read> sprites: SpriteFrame;
#else
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> clearance: Clearance;
#endif
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var trail_lattice: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var trail_sampler: sampler;

fn trail_noise(p: vec2<f32>, inv_dim: vec2<f32>) -> f32 {
    let i = floor(p); let f = fract(p); let u = f*f*(3.0-2.0*f);
    // The repeating lattice stores the random corner values. Hardware bilinear
    // filtering performs the same smooth interpolation without eight sine/hash
    // evaluations per fragment for the two noise layers. Explicit level zero
    // keeps the existing noise scale independent of screen resolution.
    return textureSampleLevel(trail_lattice, trail_sampler,
        (i + u + vec2<f32>(0.5)) * inv_dim, 0.0).r;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var trail_alpha = 1.0;
    var trail_tint = 1.0;
#ifndef CLOUD_SPRITES
    if clearance.stream.x > 0.5 {
        let uv = in.uv;
        let time = clearance.stream.y;
        var puff = false;
#ifdef VERTEX_UVS_B
        puff = in.uv_b.y < 0.0;
#endif
        var coarse_position = vec2<f32>(uv.x-time*0.13,uv.y*2.0+time*0.09);
        var fine_position = vec2<f32>(uv.x*2.7+time*0.1,uv.y*5.0-time*0.16);
        if clearance.stream.z > 4.5 && clearance.stream.z < 7.5 {
            // Dust sections grow, repartition and detach as contact ends. Their
            // UVs cannot anchor noise: remapping them reshuffles both shading
            // and erosion throughout an otherwise smoothly fading cloud.
            // World-space noise drifts slowly and continuously across sections.
            coarse_position = in.world_position.xz*0.22 + vec2<f32>(-time*0.13,time*0.09);
            fine_position = in.world_position.xz*0.60 + vec2<f32>(time*0.1,-time*0.16);
        }
        let inv_dim = 1.0 / vec2<f32>(textureDimensions(trail_lattice));
        let coarse = trail_noise(coarse_position, inv_dim);
        let fine = trail_noise(fine_position, inv_dim);
        let edge = abs(uv.y*2.0-1.0+(coarse-0.5)*0.32);
        // Noise may reshape the interior, but both geometric edges must be clear.
        let border = 1.0-smoothstep(0.55,1.0,abs(uv.y*2.0-1.0));
        var feather = (1.0-smoothstep(0.15,1.0,edge)) * border;
        if puff {
            // Low-angle sections feather on every edge, including fresh heads.
            // Their shallow ellipse cannot reveal rectangular sheets or caps.
            let radius = length(uv*2.0-vec2<f32>(1.0));
            feather = (1.0-smoothstep(0.15,1.0,radius))
                * (1.0-smoothstep(0.72,1.0,radius+(coarse-0.5)*0.18));
        }
        var dissolve = 1.0;
#ifdef VERTEX_UVS_B
        let age = in.uv_b.x;
        let erosion = smoothstep(0.22,1.0,age);
        dissolve = 1.0-smoothstep(0.0,0.38,erosion-(coarse*0.7+fine*0.3)*0.65);
        if clearance.stream.z > 4.5 && !puff {
            // Fragment-space caps preserve even brief gravel-contact clouds.
            let along = in.uv_b.y;
            let detached = smoothstep(0.05,0.20,age*clearance.stream.w);
            dissolve *= smoothstep(0.0,0.25,along)
                * (1.0-detached*smoothstep(0.75,1.0,along));
        }
#endif
        trail_alpha = feather * dissolve * (0.5+coarse*0.35+fine*0.15);
        if trail_alpha < 0.003 {
            discard;
        }
        trail_tint = 0.86+coarse*0.18;
    }
#endif
    var pbr = pbr_input_from_standard_material(in, front);
#ifdef CLOUD_SPRITES
    let sprite = sprites.slots[get_tag(in.instance_index)];
    var clearance = sprites.clearance;
    clearance.car.w = sprite.parameters.x;
    clearance.stream = vec4<f32>(0.0, 0.0, sprite.parameters.y, sprite.parameters.z);
    pbr.material.base_color *= sprite.color;
#else
    if clearance.stream.x > 0.5 {
        pbr.material.base_color = vec4<f32>(
            pbr.material.base_color.rgb * trail_tint,
            pbr.material.base_color.a * trail_alpha,
        );
    }
#endif
    if pbr.material.base_color.a < 0.003 {
        discard;
    }
    let classic = clearance.stream.w < 0.0;
    let snow = clearance.stream.z > 6.5 && clearance.stream.z < 7.5;
    var inner = 1.1;
    var outer = 3.1;
    var minimum_alpha = 0.08;
    var ground_fade = smoothstep(0.0, 0.65, in.world_position.y - clearance.car.w);
    if clearance.stream.x > 0.5 {
        inner = 0.45;
        outer = 1.15;
        // Trail vertices already follow the sampled terrain floor.
        ground_fade = 1.0;
    }
    if classic {
        // Preserve native mote height; only human-car clearance changes opacity.
        ground_fade = 1.0;
    }
    if clearance.stream.z > 3.5 && clearance.stream.z < 7.5 {
        inner = 1.25;
        outer = 3.8;
        minimum_alpha = 0.015;
    }
    let water = clearance.stream.z > 8.5 && clearance.stream.z < 9.5;
    if water {
        ground_fade = 1.0;
        // Keep the human body centre readable without clearing the tyres or
        // punching a car-sized hole in the wake. Tyres may remain mist-covered.
        inner = 0.35;
        outer = 1.15;
        minimum_alpha = 0.08;
    }
    // Only human poses enter this list. AI can be obscured by their own or
    // another driver's effects; every wake protects all humans, not its owner.
    var car_fade = 1.0;
    for (var i = 0u; i < clearance.cars.slot_count; i += 1u) {
        let car = clearance.cars.positions[i];
        if car.w > 0.0 {
            let d = in.world_position.xyz - car.xyz;
            let distance = length(vec2<f32>(dot(d, clearance.right.xyz), dot(d, clearance.up.xyz)));
            car_fade = min(car_fade, mix(minimum_alpha, 1.0, smoothstep(inner, outer, distance)));
        }
    }
    pbr.material.base_color.a *= car_fade * ground_fade;
    if pbr.material.base_color.a < 0.003 {
        discard;
    }
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, pbr.material.base_color);
    if snow {
        // Snow shares dust's density mask, but its tint must stay pure white.
        // Baked texture shading, noise shading and tone mapping turn it grey.
        out.color = vec4<f32>(vec3<f32>(1.0), out.color.a);
    }
    return out;
}
