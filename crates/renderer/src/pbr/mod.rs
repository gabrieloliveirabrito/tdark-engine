use crate::{Error, Result};
#[derive(Clone, Debug)]
pub struct Material {
    pub base_color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
}
impl Default for Material {
    fn default() -> Self {
        Self {
            base_color: [1.; 3],
            metallic: 0.,
            roughness: 0.9,
        }
    }
}
impl Material {
    pub fn validate(&self) -> Result<()> {
        if self
            .base_color
            .into_iter()
            .any(|value| !value.is_finite() || value < 0.)
            || !self.metallic.is_finite()
            || !(0. ..=1.).contains(&self.metallic)
            || !self.roughness.is_finite()
            || !(0. ..=1.).contains(&self.roughness)
        {
            return Err(Error::Invalid("material PBR".into()));
        }
        Ok(())
    }
}
#[cfg(feature = "vulkan-raster")]
mod raster;
#[cfg(feature = "vulkan-raster")]
pub use raster::{Frame, RasterRenderer};
