#include "common.hlsli"
struct Vertex {
    [[vk::location(0)]] float3 position : POSITION;
    [[vk::location(1)]] float3 normal : NORMAL;
    [[vk::location(2)]] float2 uv : TEXCOORD0;
    [[vk::location(3)]] float4 color : COLOR0;
};
Varyings main(Vertex vertex) {
    Varyings output;
    output.clip_position = mul(settings.view_projection, float4(vertex.position, 1));
    output.world_position = vertex.position;
    output.normal = vertex.normal;
    output.uv = vertex.uv;
    output.color = vertex.color;
    return output;
}
