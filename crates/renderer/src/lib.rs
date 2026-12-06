//! Renderer contracts independent from Bevy and editor state.
pub mod pbr;
pub mod scene;
use tdark_rhi::{Buffer, BufferUsage, Device};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Gpu(#[from] tdark_rhi::Error),
    #[error("Renderização nativa ainda não implementada para {0}")]
    Unsupported(String),
    #[error("Dados de renderização inválidos: {0}")]
    Invalid(String),
}
pub type Result<T> = std::result::Result<T, Error>;
pub struct GpuDraw {
    pub vertices: Buffer,
    pub indices: Buffer,
    pub index_count: u32,
    pub material: pbr::Material,
}
pub struct PreparedScene {
    pub draws: Vec<GpuDraw>,
}
impl PreparedScene {
    /// Static extraction/upload; animation, instancing and streaming remain separate milestones.
    pub fn upload(device: &Device, scene: &scene::RenderScene) -> Result<Self> {
        use tdark_core::math::{Mat3, Vec3};
        let mut draws = vec![];
        for draw in &scene.draws {
            let mesh = &draw.mesh;
            draw.material.validate()?;
            if !draw.world.is_finite()
                || draw.world.determinant().abs() < 1e-10
                || mesh.normals.len() != mesh.positions.len()
                || mesh.uvs.len() != mesh.positions.len()
                || mesh
                    .indices
                    .iter()
                    .any(|&i| i as usize >= mesh.positions.len())
                || !mesh.indices.len().is_multiple_of(3)
                || mesh.indices.is_empty()
                || mesh.indices.len() > u32::MAX as usize
            {
                return Err(Error::Invalid("geometria ou transformação".into()));
            }
            let normal_matrix = Mat3::from_mat4(draw.world).inverse().transpose();
            let mut vertices = vec![];
            for i in 0..mesh.positions.len() {
                let position = draw
                    .world
                    .transform_point3(Vec3::from_array(mesh.positions[i]));
                let normal =
                    (normal_matrix * Vec3::from_array(mesh.normals[i])).normalize_or_zero();
                let color = mesh.colors.get(i).copied().unwrap_or([1.; 4]);
                let values = position
                    .to_array()
                    .into_iter()
                    .chain(normal.to_array())
                    .chain(mesh.uvs[i])
                    .chain(color);
                for value in values {
                    if !value.is_finite() {
                        return Err(Error::Invalid("atributo não finito".into()));
                    }
                    vertices.extend(value.to_le_bytes());
                }
            }
            let indices = mesh
                .indices
                .iter()
                .flat_map(|i| i.to_le_bytes())
                .collect::<Vec<_>>();
            draws.push(GpuDraw {
                vertices: device.upload(&vertices, BufferUsage::VERTEX)?,
                indices: device.upload(&indices, BufferUsage::INDEX)?,
                index_count: mesh.indices.len() as u32,
                material: draw.material.clone(),
            });
        }
        Ok(Self { draws })
    }
}
