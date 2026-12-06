use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphicsBackend {
    #[default]
    Auto,
    Vulkan,
    DirectX12,
    Metal,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reconstruction {
    Off,
    #[default]
    Auto,
    Dlss,
    Fsr,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReconstructionQuality {
    #[default]
    NativeAa,
    Quality,
    Balanced,
    Performance,
    UltraPerformance,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RayTracing {
    #[default]
    Off,
    Realtime,
    Reference,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RayTracingQuality {
    Performance,
    #[default]
    High,
    Ultra,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShadowQuality {
    Medium,
    #[default]
    High,
    Ultra,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GraphicsSettings {
    pub backend: GraphicsBackend,
    pub reconstruction: Reconstruction,
    pub reconstruction_quality: ReconstructionQuality,
    pub frame_generation: Reconstruction,
    pub ray_tracing: RayTracing,
    pub ray_tracing_quality: RayTracingQuality,
    pub path_tracing_denoise: bool,
    pub shadow_quality: ShadowQuality,
    pub sharpness: f32,
    pub exposure_ev100: f32,
    pub bloom: bool,
    pub raster_reflections: RasterReflections,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RasterReflections {
    pub ssr: bool,
    pub planar: bool,
    pub probes: bool,
    pub planar_scale: f32,
    pub probe_resolution: u32,
}
impl Default for RasterReflections {
    fn default() -> Self {
        Self {
            ssr: true,
            planar: true,
            probes: true,
            planar_scale: 0.5,
            probe_resolution: 256,
        }
    }
}
impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            backend: GraphicsBackend::Auto,
            reconstruction: Reconstruction::Auto,
            reconstruction_quality: ReconstructionQuality::NativeAa,
            frame_generation: Reconstruction::Off,
            ray_tracing: RayTracing::Off,
            ray_tracing_quality: RayTracingQuality::High,
            path_tracing_denoise: true,
            shadow_quality: ShadowQuality::High,
            sharpness: 0.15,
            exposure_ev100: 9.7,
            bloom: true,
            raster_reflections: Default::default(),
        }
    }
}
impl GraphicsSettings {
    pub fn validate(&self) -> bool {
        self.raster_reflections.planar_scale.is_finite()
            && (0.1..=1.).contains(&self.raster_reflections.planar_scale)
            && (64..=1024).contains(&self.raster_reflections.probe_resolution)
            && self.sharpness.is_finite()
            && (0. ..=1.).contains(&self.sharpness)
            && self.exposure_ev100.is_finite()
            && (-6. ..=20.).contains(&self.exposure_ev100)
    }
}
