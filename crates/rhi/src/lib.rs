//! Native GPU resource ownership. Backend types and unsafe code stay internal.
pub mod memory;
pub mod resources;
pub mod synchronization;
mod vulkan;

pub use memory::Memory;
pub use resources::{Buffer, BufferUsage, MemoryStats};
pub use resources::{
    Draw, PipelineDesc, RasterPipeline, RenderTarget, VertexAttribute, VertexFormat,
};
pub use vulkan::AdapterInfo;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Backend Vulkan indisponível: {0}")]
    Unavailable(String),
    #[error("Operação Vulkan: {0}")]
    Vulkan(String),
    #[error("Recurso inválido: {0}")]
    Invalid(&'static str),
}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone)]
pub struct Device(vulkan::Device);
impl Device {
    pub fn create_target(&self, width: u32, height: u32) -> Result<RenderTarget> {
        self.0.create_target(width, height).map(RenderTarget)
    }
    pub fn create_pipeline(&self, desc: &PipelineDesc<'_>) -> Result<RasterPipeline> {
        self.0.create_pipeline(desc).map(RasterPipeline)
    }
    /// Headless raster pass with readback. No surface/presentation is implied.
    pub fn render(
        &self,
        target: &RenderTarget,
        pipeline: &RasterPipeline,
        draws: &[Draw<'_>],
        clear: [f32; 4],
    ) -> Result<Vec<u8>> {
        self.0.render(&target.0, &pipeline.0, draws, clear, true)
    }
    pub fn draw(
        &self,
        target: &RenderTarget,
        pipeline: &RasterPipeline,
        draws: &[Draw<'_>],
        clear: [f32; 4],
    ) -> Result<()> {
        self.0
            .render(&target.0, &pipeline.0, draws, clear, false)
            .map(|_| ())
    }
    /// # Safety
    /// Win32 handles must remain valid until both the device and surface are dropped.
    #[cfg(windows)]
    pub unsafe fn vulkan_window(hwnd: isize, hinstance: isize) -> Result<(Self, Surface)> {
        let (device, surface) = unsafe { vulkan::Device::for_window(hwnd, hinstance) }?;
        Ok((Self(device), Surface(surface)))
    }
    pub fn vulkan() -> Result<Self> {
        vulkan::Device::new().map(Self)
    }
    pub fn adapter(&self) -> &AdapterInfo {
        &self.0.info
    }
    pub fn memory_stats(&self) -> MemoryStats {
        self.0.stats()
    }
    pub fn create_buffer(&self, size: u64, usage: BufferUsage, memory: Memory) -> Result<Buffer> {
        self.0.create_buffer(size, usage, memory).map(Buffer)
    }
    pub fn upload(&self, bytes: &[u8], usage: BufferUsage) -> Result<Buffer> {
        let staging =
            self.create_buffer(bytes.len() as u64, BufferUsage::TRANSFER, Memory::Upload)?;
        staging.write(0, bytes)?;
        let output = self.create_buffer(bytes.len() as u64, usage, Memory::Device)?;
        self.copy(&staging, &output, bytes.len() as u64)?;
        Ok(output)
    }
    /// Synchronous transfer. Resources remain borrowed through fence completion.
    pub fn copy(&self, source: &Buffer, destination: &Buffer, size: u64) -> Result<()> {
        self.0.copy(&source.0, &destination.0, size)
    }
    pub fn download(&self, source: &Buffer) -> Result<Vec<u8>> {
        let readback = self.create_buffer(source.len(), BufferUsage::TRANSFER, Memory::Readback)?;
        self.copy(source, &readback, source.len())?;
        readback.read()
    }
}
#[cfg(windows)]
pub struct Surface(vulkan::Surface);
#[cfg(windows)]
impl Surface {
    pub fn present(&mut self, target: &RenderTarget, width: u32, height: u32) -> Result<bool> {
        self.0.present(&target.0, [width, height])
    }
    pub fn presented(&self) -> u64 {
        self.0.presented
    }
    pub fn recreations(&self) -> u64 {
        self.0.recreations
    }
}
