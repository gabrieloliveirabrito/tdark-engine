#include "common.hlsli"
float geometry(float cosine, float k) { return cosine / max(cosine * (1-k) + k, 1e-5); }
float4 main(Varyings input) : SV_Target {
    const float pi = 3.14159265359;
    float3 n = input.normal * rsqrt(max(dot(input.normal,input.normal),1e-8));
    float3 delta = settings.camera.xyz - input.world_position;
    float3 v = delta * rsqrt(max(dot(delta,delta),1e-8));
    float3 l = normalize(settings.light.xyz);
    float3 sum = v+l;
    float3 h = sum * rsqrt(max(dot(sum,sum),1e-8));
    float nl = saturate(dot(n,l));
    float nv = max(saturate(dot(n,v)), 1e-4);
    float nh = saturate(dot(n,h));
    float vh = saturate(dot(v,h));
    float3 base = settings.base_color.rgb * input.color.rgb;
    float metallic = saturate(settings.surface.x);
    float roughness = clamp(settings.surface.y,0.045,1);
    float alpha = roughness * roughness;
    float alpha2 = alpha * alpha;
    float denominator = nh * nh * (alpha2-1) + 1;
    float distribution = alpha2 / max(pi * denominator * denominator, 1e-7);
    float k = (roughness+1)*(roughness+1)/8;
    float g = geometry(nl,k)*geometry(nv,k);
    float3 f0 = lerp(float3(0.04,0.04,0.04),base,metallic);
    float3 fresnel = f0 + (1-f0)*pow(1-vh,5);
    float3 specular = distribution*g*fresnel/max(4*nl*nv,1e-4);
    float3 diffuse = (1-fresnel)*(1-metallic)*base/pi;
    float3 color = ((diffuse+specular)*settings.light.w*nl + base*settings.surface.z)*settings.surface.w;
    color = max(color,0);
    color = saturate((color*(2.51*color+0.03))/(color*(2.43*color+0.59)+0.14));
    color = float3(color.r<=0.0031308?12.92*color.r:1.055*pow(color.r,1.0/2.4)-0.055,
                   color.g<=0.0031308?12.92*color.g:1.055*pow(color.g,1.0/2.4)-0.055,
                   color.b<=0.0031308?12.92*color.b:1.055*pow(color.b,1.0/2.4)-0.055);
    return float4(color,1);
}
