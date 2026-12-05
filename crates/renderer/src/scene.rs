use crate::{Error, Result, pbr::Material};
use tdark_core::{
    geometry::MeshData,
    math::Mat4,
    scene::{EntityId, Scene},
    simulation::Snapshot,
};

pub struct CpuDraw {
    pub id: Option<EntityId>,
    pub mesh: MeshData,
    pub world: Mat4,
    pub material: Material,
}
pub struct RenderScene {
    pub draws: Vec<CpuDraw>,
}
impl RenderScene {
    /// Reject unsupported assets explicitly; the host must not silently drop them.
    pub fn extract(scene: &Scene, poses: Option<&Snapshot>, alpha: f32) -> Result<Self> {
        if !alpha.is_finite() || !(0. ..=1.).contains(&alpha) {
            return Err(Error::Invalid("interpolação".into()));
        }
        scene.validate().map_err(Error::Invalid)?;
        if !scene.terrain.paint.layers.is_empty() || !scene.vegetation.is_empty() {
            return Err(Error::Unsupported("materiais de terreno/vegetação".into()));
        }
        let mut draws = vec![CpuDraw {
            id: None,
            mesh: MeshData::terrain(&scene.terrain),
            world: Mat4::IDENTITY,
            material: Material::default(),
        }];
        for entity in &scene.entities {
            if !scene.render_visible(entity.id) {
                continue;
            }
            if entity.animator.is_some()
                || entity.gltf_asset.is_some()
                || entity
                    .surface_mesh
                    .as_ref()
                    .is_some_and(|surface| surface.render)
                || entity.camera_anchor.is_some()
                || entity.bone_socket.is_some()
            {
                return Err(Error::Unsupported(format!(
                    "modelo/superfície de {}",
                    entity.name
                )));
            }
            let Some(renderer) = &entity.mesh else {
                continue;
            };
            if renderer.emissive != [0.; 3] {
                return Err(Error::Unsupported("material emissivo".into()));
            }
            let world = poses
                .map(|poses| poses.world_matrix(entity.id, alpha))
                .unwrap_or_else(|| scene.world_matrix(entity.id));
            draws.push(CpuDraw {
                id: Some(entity.id),
                mesh: MeshData::primitive(renderer.primitive, renderer.tessellation),
                world,
                material: Material {
                    base_color: renderer.color,
                    metallic: renderer.metallic,
                    roughness: renderer.roughness,
                },
            });
        }
        Ok(Self { draws })
    }
}
