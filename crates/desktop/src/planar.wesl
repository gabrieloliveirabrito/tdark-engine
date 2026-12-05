import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};
import bevy_pbr::render::mesh_view_bindings::view;

struct Reflection {
    clip_from_world: mat4x4<f32>,
    normal: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> reflection: Reflection;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var reflection_image: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var reflection_sampler: sampler;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var input = pbr_input_from_standard_material(in, front);
    input.material.base_color = alpha_discard(input.material.flags, input.material.alpha_cutoff, input.material.base_color);
    var output: FragmentOutput;
    output.color = apply_pbr_lighting(input);
    let clip = reflection.clip_from_world * in.world_position;
    let uv = clip.xy / clip.w * vec2(0.5, -0.5) + vec2(0.5);
    if clip.w > 0.0 && all(uv >= vec2(0.0)) && all(uv <= vec2(1.0))
        && abs(dot(normalize(in.world_normal), reflection.normal.xyz)) > 0.8 {
        let radiance = textureSample(reflection_image, reflection_sampler, uv).rgb;
        output.color = vec4(radiance * view.exposure * input.material.base_color.rgb, input.material.base_color.a);
    }
    output.color = main_pass_post_lighting_processing(input, output.color);
    return output;
}
