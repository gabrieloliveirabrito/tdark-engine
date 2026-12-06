struct SourceVertex { position_weight: vec4<f32>, root_flex: vec4<f32> }
struct PackedVertex { a: vec4<f32>, b: vec4<f32>, tangent: vec4<f32> }
struct Wind { velocity_time: vec4<f32>, gust: vec4<f32>, mesh_info: vec4<u32> }
@group(0) @binding(0) var<storage, read> source: array<SourceVertex>;
@group(0) @binding(1) var<storage, read_write> destination: array<PackedVertex>;
@group(0) @binding(2) var<uniform> wind: Wind;
@compute @workgroup_size(64)
fn deform(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= wind.mesh_info.x { return; }
    let vertex = source[id.x];
    let position = vertex.root_flex.xyz;
    let seconds = wind.velocity_time.w;
    let velocity = wind.velocity_time.xyz;
    let phase = position.x * 0.61 + position.z * 0.43 + wind.gust.w * 0.013;
    let gust = sin(seconds * wind.gust.y * 6.28318530718 + phase * 0.1);
    let wave = sin(seconds * 1.7 + phase);
    let direction = velocity / max(length(velocity), 0.00001);
    let sway = velocity * wave + direction * gust * wind.gust.x;
    let cross = vec3(-direction.z, 0.0, direction.x) * sin(seconds * 2.3 + phase * 1.9) * wind.gust.z;
    let weight = clamp(vertex.position_weight.w, 0.0, 1.0);
    let offset = (sway + cross) * weight * weight * 0.035 * vertex.root_flex.w;
    let index = id.x + wind.mesh_info.y;
    destination[index].a = vec4(vertex.position_weight.xyz + offset, destination[index].a.w);
}
