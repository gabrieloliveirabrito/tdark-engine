// Edge-aware à-trous display filter. Never feeds filtered pixels into accumulation.
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var guide: texture_2d<f32>;
@group(0) @binding(2) var output: texture_storage_2d<rgba16float, write>;
@group(0) @binding(3) var albedo: texture_2d<f32>;

fn luminance(color: vec3<f32>) -> f32 {
    return dot(color, vec3(0.2126, 0.7152, 0.0722));
}

fn filter_pixel(id: vec3<u32>, step: i32) {
    let size = textureDimensions(source);
    if any(id.xy >= size) { return; }
    let position = vec2i(id.xy);
    let center = textureLoad(source, position, 0).rgb;
    let surface = textureLoad(guide, position, 0);
    let center_albedo = textureLoad(albedo, position, 0).rgb;
    let center_luma = luminance(center);
    let color_sigma = max(0.025, center_luma * 0.6);
    var result = vec3(0.0);
    var total = 0.0;
    let kernel = array<f32, 5>(1.0, 4.0, 6.0, 4.0, 1.0);
    for (var y = -2; y <= 2; y += 1) {
        for (var x = -2; x <= 2; x += 1) {
            let pixel = clamp(position + vec2i(x, y) * step, vec2i(0), vec2i(size) - 1);
            let neighbor_surface = textureLoad(guide, pixel, 0);
            let color = textureLoad(source, pixel, 0).rgb;
            let neighbor_albedo = textureLoad(albedo, pixel, 0).rgb;
            let albedo_weight = exp(-length(neighbor_albedo - center_albedo) / 0.08);
            let normal_weight = pow(max(dot(surface.xyz, neighbor_surface.xyz), 0.0), 64.0);
            let both_sky = surface.a >= 65000.0 && neighbor_surface.a >= 65000.0;
            let depth_sigma = max(0.005, surface.a * 0.01 * f32(step));
            let depth_weight = exp(-abs(surface.a - neighbor_surface.a) / depth_sigma);
            let edge_weight = select(normal_weight * depth_weight, 1.0, both_sky);
            let range_weight = exp(-abs(luminance(color) - center_luma) / color_sigma);
            let weight = kernel[u32(x + 2)] * kernel[u32(y + 2)] * edge_weight * range_weight * albedo_weight;
            result += color * weight;
            total += weight;
        }
    }
    textureStore(output, position, vec4(result / max(total, 0.00001), 1.0));
}
@compute @workgroup_size(8, 8, 1)
fn denoise1(@builtin(global_invocation_id) id: vec3<u32>) { filter_pixel(id, 1); }
@compute @workgroup_size(8, 8, 1)
fn denoise2(@builtin(global_invocation_id) id: vec3<u32>) { filter_pixel(id, 2); }
@compute @workgroup_size(8, 8, 1)
fn denoise4(@builtin(global_invocation_id) id: vec3<u32>) { filter_pixel(id, 4); }
