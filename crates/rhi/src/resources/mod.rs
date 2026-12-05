use crate::{Result, vulkan};
#[derive(Clone, Copy, Debug)]
pub struct BufferUsage(pub(crate) u32);
impl BufferUsage {
    pub const TRANSFER: Self = Self(0);
    pub const VERTEX: Self = Self(1);
    pub const INDEX: Self = Self(2);
    pub const UNIFORM: Self = Self(4);
    pub const STORAGE: Self = Self(8);
}
impl std::ops::BitOr for BufferUsage {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}
#[derive(Clone)]
pub struct Buffer(pub(crate) vulkan::Buffer);
impl Buffer {
    pub fn len(&self) -> u64 {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn write(&self, offset: u64, bytes: &[u8]) -> Result<()> {
        self.0.write(offset, bytes)
    }
    pub fn read(&self) -> Result<Vec<u8>> {
        self.0.read()
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoryStats {
    pub buffers: u64,
    pub allocated_bytes: u64,
}

#[derive(Clone, Copy, Debug)]
pub enum VertexFormat {
    Float2,
    Float3,
    Float4,
}
#[derive(Clone, Copy, Debug)]
pub struct VertexAttribute {
    pub location: u32,
    pub offset: u32,
    pub format: VertexFormat,
}
pub struct PipelineDesc<'a> {
    pub vertex_spirv: &'a [u32],
    pub fragment_spirv: &'a [u32],
    pub vertex_stride: u32,
    pub attributes: &'a [VertexAttribute],
    pub push_constant_bytes: u32,
}
pub struct RasterPipeline(pub(crate) vulkan::Pipeline);
pub struct RenderTarget(pub(crate) vulkan::Target);
pub struct Draw<'a> {
    pub vertices: &'a Buffer,
    pub indices: &'a Buffer,
    pub index_count: u32,
    pub constants: &'a [u8],
}
