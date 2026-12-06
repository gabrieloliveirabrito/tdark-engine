use crate::{Error, PreparedScene, Result};
use tdark_core::math::{Mat4, Vec3};
use tdark_rhi::{
    Device, Draw, PipelineDesc, RasterPipeline, RenderTarget, VertexAttribute, VertexFormat,
};
pub struct Frame {
    pub view_projection: Mat4,
    pub camera: Vec3,
    pub light_direction: Vec3,
    pub light_intensity: f32,
    pub ambient: f32,
    pub exposure: f32,
}
pub struct RasterRenderer {
    pipeline: RasterPipeline,
}
fn spirv(bytes: &[u8]) -> Vec<u32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&v| u32::from_le_bytes(v))
        .collect()
}
impl RasterRenderer {
    pub fn new(device: &Device) -> Result<Self> {
        let vertex = spirv(include_bytes!(concat!(env!("OUT_DIR"), "/pbr.vert.spv")));
        let fragment = spirv(include_bytes!(concat!(env!("OUT_DIR"), "/pbr.frag.spv")));
        let attributes = [
            VertexAttribute {
                location: 0,
                offset: 0,
                format: VertexFormat::Float3,
            },
            VertexAttribute {
                location: 1,
                offset: 12,
                format: VertexFormat::Float3,
            },
            VertexAttribute {
                location: 2,
                offset: 24,
                format: VertexFormat::Float2,
            },
            VertexAttribute {
                location: 3,
                offset: 32,
                format: VertexFormat::Float4,
            },
        ];
        let pipeline = device.create_pipeline(&PipelineDesc {
            vertex_spirv: &vertex,
            fragment_spirv: &fragment,
            vertex_stride: 48,
            attributes: &attributes,
            push_constant_bytes: 128,
        })?;
        Ok(Self { pipeline })
    }
    pub fn render(
        &self,
        device: &Device,
        target: &RenderTarget,
        scene: &PreparedScene,
        frame: &Frame,
    ) -> Result<Vec<u8>> {
        self.render_inner(device, target, scene, frame, true)
    }
    pub fn draw(
        &self,
        device: &Device,
        target: &RenderTarget,
        scene: &PreparedScene,
        frame: &Frame,
    ) -> Result<()> {
        self.render_inner(device, target, scene, frame, false)
            .map(|_| ())
    }
    fn render_inner(
        &self,
        device: &Device,
        target: &RenderTarget,
        scene: &PreparedScene,
        frame: &Frame,
        read_pixels: bool,
    ) -> Result<Vec<u8>> {
        if !frame.view_projection.is_finite()
            || !frame.camera.is_finite()
            || !frame.light_direction.is_finite()
            || frame.light_direction.length_squared() < 1e-10
            || [frame.exposure, frame.ambient, frame.light_intensity]
                .iter()
                .any(|v| !v.is_finite() || *v < 0.)
        {
            return Err(Error::Invalid("câmera ou iluminação".into()));
        }
        let light = frame.light_direction.normalize();
        for draw in &scene.draws {
            draw.material.validate()?;
        }
        let constants = scene
            .draws
            .iter()
            .map(|draw| {
                frame
                    .view_projection
                    .to_cols_array()
                    .into_iter()
                    .chain([
                        draw.material.base_color[0],
                        draw.material.base_color[1],
                        draw.material.base_color[2],
                        1.,
                    ])
                    .chain([
                        draw.material.metallic,
                        draw.material.roughness,
                        frame.ambient,
                        frame.exposure,
                    ])
                    .chain([frame.camera.x, frame.camera.y, frame.camera.z, 0.])
                    .chain([light.x, light.y, light.z, frame.light_intensity])
                    .flat_map(f32::to_le_bytes)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let draws = scene
            .draws
            .iter()
            .zip(&constants)
            .map(|(draw, constants)| Draw {
                vertices: &draw.vertices,
                indices: &draw.indices,
                index_count: draw.index_count,
                constants,
            })
            .collect::<Vec<_>>();
        if read_pixels {
            Ok(device.render(target, &self.pipeline, &draws, [0.02, 0.03, 0.05, 1.])?)
        } else {
            device.draw(target, &self.pipeline, &draws, [0.02, 0.03, 0.05, 1.])?;
            Ok(Vec::new())
        }
    }
}
