#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::apply_pbr_lighting,
}
#import reverserally::paint_tonemapping::post_lighting

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    let pbr = pbr_input_from_standard_material(in, front);
    var out: FragmentOutput;
    out.color = post_lighting(pbr, apply_pbr_lighting(pbr));
    return out;
}
