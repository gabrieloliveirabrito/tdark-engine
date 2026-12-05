//! Keep raytracing geometry in the same pose as Bevy's GPU-skinned raster mesh.
//! This CPU path handles four joint influences and skips unchanged poses.
use crate::{graphics, state::EditorState};
use bevy::{
    mesh::{
        VertexAttributeValues,
        morph::{MeshMorphWeights, MorphAttributes, MorphWeights},
        skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    },
    prelude::*,
    render::renderer::RenderDevice,
    solari::{SolariPlugins, prelude::RaytracingMesh3d},
};
use std::collections::HashMap;

struct Vertex {
    position: Vec3,
    normal: Vec3,
    tangent: Vec4,
    joints: [u16; 4],
    weights: [f32; 4],
}
pub struct DeformedMesh {
    source: AssetId<Mesh>,
    output: Handle<Mesh>,
    vertices: Vec<Vertex>,
    matrices: Vec<Mat4>,
    weights: Vec<f32>,
}

fn create(
    source_id: AssetId<Mesh>,
    source: &Mesh,
    skin: &SkinnedMesh,
    assets: &mut Assets<Mesh>,
) -> Option<DeformedMesh> {
    let copy = graphics::raytracing_mesh(source)?;
    let positions = copy.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let normals = copy.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?;
    let VertexAttributeValues::Float32x4(tangents) = copy.attribute(Mesh::ATTRIBUTE_TANGENT)?
    else {
        return None;
    };
    let VertexAttributeValues::Uint16x4(joints) = source.attribute(Mesh::ATTRIBUTE_JOINT_INDEX)?
    else {
        return None;
    };
    let VertexAttributeValues::Float32x4(weights) =
        source.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)?
    else {
        return None;
    };
    let count = positions.len();
    if [normals.len(), tangents.len(), joints.len(), weights.len()]
        .iter()
        .any(|&length| length != count)
        || joints
            .iter()
            .flatten()
            .any(|&index| usize::from(index) >= skin.joints.len())
    {
        return None;
    }
    let vertices = (0..count)
        .map(|index| Vertex {
            position: Vec3::from_array(positions[index]),
            normal: Vec3::from_array(normals[index]),
            tangent: Vec4::from_array(tangents[index]),
            joints: joints[index],
            weights: weights[index],
        })
        .collect();
    Some(DeformedMesh {
        source: source_id,
        output: assets.add(copy),
        vertices,
        matrices: Vec::new(),
        weights: Vec::new(),
    })
}

pub fn update(
    mut commands: Commands,
    state: Res<EditorState>,
    device: Res<RenderDevice>,
    mut meshes: ResMut<Assets<Mesh>>,
    bindposes: Res<Assets<SkinnedMeshInverseBindposes>>,
    transforms: Query<&GlobalTransform>,
    weights: Query<&MorphWeights>,
    entities: Query<
        (
            Entity,
            &Mesh3d,
            &SkinnedMesh,
            &GlobalTransform,
            Option<&RaytracingMesh3d>,
            Option<&MeshMorphWeights>,
        ),
        Without<crate::selection::SelectionMesh>,
    >,
    mut cache: Local<HashMap<Entity, DeformedMesh>>,
) {
    let enabled = state.settings.current.graphics.ray_tracing
        != tdark_core::graphics::RayTracing::Off
        && device
            .features()
            .contains(SolariPlugins::required_wgpu_features_for(device.features()));
    cache.retain(|entity, _| entities.contains(*entity));
    for (entity, source, skin, global, ray, morph) in &entities {
        if !enabled {
            if ray.is_some() {
                commands.entity(entity).remove::<RaytracingMesh3d>();
            }
            cache.remove(&entity);
            continue;
        }
        let Some(bindposes) = bindposes.get(&skin.inverse_bindposes) else {
            continue;
        };
        if bindposes.len() != skin.joints.len() {
            continue;
        }
        let inverse_mesh = global.to_matrix().inverse();
        let matrices = skin
            .joints
            .iter()
            .zip(bindposes.iter())
            .map(|(joint, bind)| {
                transforms
                    .get(*joint)
                    .map(|transform| inverse_mesh * transform.to_matrix() * *bind)
            })
            .collect::<Result<Vec<_>, _>>();
        let Ok(matrices) = matrices else { continue };
        if matrices.iter().any(|matrix| !matrix.is_finite()) {
            continue;
        }
        if cache
            .get(&entity)
            .is_none_or(|copy| copy.source != source.id())
        {
            let Some(original) = meshes.get(&source.0).cloned() else {
                continue;
            };
            let Some(copy) = create(source.id(), &original, skin, &mut meshes) else {
                continue;
            };
            cache.insert(entity, copy);
        }
        let copy = cache.get_mut(&entity).unwrap();
        let current_weights = match morph {
            Some(MeshMorphWeights::Value { weights }) => weights.clone(),
            Some(MeshMorphWeights::Reference(entity)) => weights
                .get(*entity)
                .map(|weights| weights.weights().to_vec())
                .unwrap_or_default(),
            None => Vec::new(),
        };
        if copy.matrices == matrices && copy.weights == current_weights {
            continue;
        }
        let active = current_weights
            .iter()
            .enumerate()
            .filter(|(_, weight)| weight.abs() > f32::EPSILON)
            .collect::<Vec<_>>();
        let offsets = if active.is_empty() {
            Vec::new()
        } else {
            let mut offsets = vec![MorphAttributes::default(); copy.vertices.len()];
            if let Some(targets) = meshes.get(&source.0).and_then(Mesh::morph_targets) {
                for (target, weight) in active {
                    for (index, offset) in offsets.iter_mut().enumerate() {
                        if let Some(delta) = targets.get(target * copy.vertices.len() + index) {
                            offset.position += delta.position * *weight;
                            offset.normal += delta.normal * *weight;
                            offset.tangent += delta.tangent * *weight;
                        }
                    }
                }
            }
            offsets
        };
        let Some(mut output) = meshes.get_mut(&copy.output) else {
            continue;
        };
        let Some(VertexAttributeValues::Float32x3(mut positions)) =
            output.remove_attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            continue;
        };
        let Some(VertexAttributeValues::Float32x3(mut normals)) =
            output.remove_attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            continue;
        };
        let Some(VertexAttributeValues::Float32x4(mut tangents)) =
            output.remove_attribute(Mesh::ATTRIBUTE_TANGENT)
        else {
            continue;
        };
        for (index, vertex) in copy.vertices.iter().enumerate() {
            let mut skin = Mat4::ZERO;
            let total = vertex.weights.iter().sum::<f32>();
            if total <= f32::EPSILON {
                continue;
            }
            for (&joint, &weight) in vertex.joints.iter().zip(&vertex.weights) {
                skin += matrices[usize::from(joint)] * (weight / total);
            }
            let linear = Mat3::from_mat4(skin);
            let determinant = linear.determinant();
            if determinant.abs() < 1e-8 {
                continue;
            }
            let delta = offsets.get(index).copied().unwrap_or_default();
            let normal =
                (linear.inverse().transpose() * (vertex.normal + delta.normal)).normalize_or_zero();
            let tangent = linear * (vertex.tangent.truncate() + delta.tangent);
            let tangent = (tangent - normal * tangent.dot(normal)).normalize_or_zero();
            positions[index] = skin
                .transform_point3(vertex.position + delta.position)
                .to_array();
            normals[index] = normal.to_array();
            tangents[index] = tangent
                .extend(vertex.tangent.w * determinant.signum())
                .to_array();
        }
        output.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        output.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        output.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
        copy.matrices = matrices;
        copy.weights = current_weights;
        if ray.is_none_or(|ray| ray.0 != copy.output) {
            commands
                .entity(entity)
                .insert(RaytracingMesh3d(copy.output.clone()));
        }
    }
}
