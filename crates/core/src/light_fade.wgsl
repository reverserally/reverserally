#define_import_path reverserally::light_fade

#import bevy_pbr::mesh_bindings::mesh

// Recorded dusk/dawn strength stored per mesh instance; see light_fade.rs.
// Untagged meshes read zero, matching an unlit night fill.
fn strength(instance_index: u32) -> f32 {
    return bitcast<f32>(mesh[instance_index].tag);
}
