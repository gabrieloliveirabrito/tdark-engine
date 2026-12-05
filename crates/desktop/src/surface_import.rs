//! Freeze an imported static model's triangles for physics and planting.
//! The original model and its PBR materials remain responsible for rendering.
use crate::{state::EditorState, view::RenderCache};
use bevy::{mesh::Indices, prelude::*};
use tdark_core::{
    scene::{BodyKind, Collider},
    surface::SurfaceMesh,
};

pub fn install(app: &mut App) {
    app.add_systems(
        PostUpdate,
        capture.after(bevy::transform::TransformSystems::Propagate),
    );
}

fn capture(
    mut state: ResMut<EditorState>,
    render: Res<RenderCache>,
    meshes: Res<Assets<Mesh>>,
    children: Query<&Children>,
    geometry: Query<(
        &Mesh3d,
        &GlobalTransform,
        Has<bevy::mesh::skinning::SkinnedMesh>,
    )>,
) {
    let Some(id) = state.capture_surface.take() else {
        return;
    };
    if state.session.is_some() {
        return;
    }
    let Some(entity) = state.scene.entity(id) else {
        return;
    };
    if entity.mesh.is_none() && entity.gltf_asset.is_none() {
        return;
    }
    if entity.body != BodyKind::Fixed {
        state.log("Superfície de pintura exige um corpo fixo.");
        return;
    }
    let Some((root, _)) = render.objects.get(&id) else {
        state.log("Aguarde o carregamento do modelo antes de gerar a superfície.");
        return;
    };
    let from_world = state.scene.world_matrix(id).inverse();
    let mut pending = vec![*root];
    let mut surface = SurfaceMesh {
        render: false,
        plantable: true,
        ..default()
    };
    while let Some(node) = pending.pop() {
        if let Ok(children) = children.get(node) {
            pending.extend(children.iter());
        }
        let Ok((handle, transform, skinned)) = geometry.get(node) else {
            continue;
        };
        if skinned {
            state.log("Superfícies de pintura aceitam malhas estáticas; o modelo contém uma skin.");
            return;
        }
        let Some(mesh) = meshes.get(&handle.0) else {
            continue;
        };
        if mesh.primitive_topology() != bevy::mesh::PrimitiveTopology::TriangleList {
            continue;
        }
        let Some(vertices) = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|attribute| attribute.as_float3())
        else {
            continue;
        };
        let matrix = from_world * transform.to_matrix();
        let offset = surface.vertices.len() as u32;
        surface.vertices.extend(
            vertices
                .iter()
                .map(|position| matrix.transform_point3(Vec3::from_array(*position))),
        );
        let indices: Vec<u32> = match mesh.indices() {
            Some(Indices::U16(indices)) => indices.iter().map(|index| u32::from(*index)).collect(),
            Some(Indices::U32(indices)) => indices.clone(),
            None => (0..vertices.len() as u32).collect(),
        };
        for triangle in indices.chunks_exact(3) {
            let mut triangle = [
                triangle[0] + offset,
                triangle[1] + offset,
                triangle[2] + offset,
            ];
            if matrix.determinant() < 0. {
                triangle.swap(1, 2);
            }
            surface.triangles.push(triangle);
        }
    }
    if surface.triangles.is_empty() {
        state.log("Nenhum triângulo carregado; aguarde a importação do modelo.");
        return;
    }
    let count = surface.triangles.len();
    state.checkpoint();
    if let Some(entity) = state
        .scene
        .entities
        .iter_mut()
        .find(|entity| entity.id == id)
    {
        entity.surface_mesh = Some(surface);
        entity
            .collider
            .get_or_insert(Collider {
                sensor: false,
                layer: 1,
                friction: 0.8,
                restitution: 0.,
                surface: "stone".into(),
            })
            .sensor = false;
    }
    state.dirty = true;
    state.log(format!(
        "Superfície gerada: {count} triângulos; materiais do modelo preservados."
    ));
}
