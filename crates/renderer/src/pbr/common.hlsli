struct DrawConstants {
    float4x4 view_projection;
    float4 base_color;
    float4 surface; // metallic, roughness, ambient, exposure
    float4 camera;
    float4 light; // world direction to light, radiance scale
};
[[vk::push_constant]] ConstantBuffer<DrawConstants> settings;
struct Varyings {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float3 world_position : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float2 uv : TEXCOORD2;
    [[vk::location(3)]] float4 color : COLOR0;
};
