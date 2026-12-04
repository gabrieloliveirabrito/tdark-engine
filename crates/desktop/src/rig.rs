//! Suggest editable capsules from glTF joint positions.
use bevy::prelude::*;
use tdark_core::scene::{Ragdoll, RagdollBone};
pub fn suggest(gltf: &gltf::Gltf) -> Ragdoll {
    let mut matrices = std::collections::HashMap::new();
    let mut parent_map = std::collections::HashMap::new();
    fn walk(
        node: gltf::Node,
        parent: Mat4,
        out: &mut std::collections::HashMap<usize, Mat4>,
        parents: &mut std::collections::HashMap<usize, usize>,
    ) {
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        out.insert(node.index(), world);
        for child in node.children() {
            parents.insert(child.index(), node.index());
            walk(child, world, out, parents);
        }
    }
    for scene in gltf.scenes() {
        for node in scene.nodes() {
            walk(node, Mat4::IDENTITY, &mut matrices, &mut parent_map);
        }
    }
    let joints = gltf
        .skins()
        .next()
        .map(|s| s.joints().collect::<Vec<_>>())
        .unwrap_or_default();
    let indexes = joints
        .iter()
        .enumerate()
        .map(|(i, n)| (n.index(), i))
        .collect::<std::collections::HashMap<_, _>>();
    let mut setup = vec![];
    for (i, node) in joints.iter().enumerate() {
        let world = matrices
            .get(&node.index())
            .copied()
            .unwrap_or(Mat4::IDENTITY);
        let (_, node_rotation, origin) = world.to_scale_rotation_translation();
        let end = node
            .children()
            .find(|n| indexes.contains_key(&n.index()))
            .and_then(|n| matrices.get(&n.index()))
            .map(|m| m.transform_point3(Vec3::ZERO))
            .unwrap_or(origin + Vec3::Y * 0.15);
        let delta = end - origin;
        let length = delta.length().max(0.05);
        let radius = (length * 0.22).clamp(0.025, 0.18);
        let direction = delta.normalize_or_zero();
        let rotation = if direction == Vec3::ZERO {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_arc(Vec3::Y, direction)
        };
        let parent = parent_map
            .get(&node.index())
            .and_then(|p| indexes.get(p))
            .copied()
            .filter(|p| *p != i);
        setup.push(RagdollBone {
            name: node
                .name()
                .map(str::to_string)
                .unwrap_or_else(|| format!("bone_{}", node.index())),
            parent,
            joint_origin: origin,
            center: (origin + end) * 0.5,
            rotation,
            node_rotation,
            radius,
            half_length: (length * 0.5 - radius).max(0.),
            mass_kg: (length * 8.).max(0.2),
        });
    }
    Ragdoll {
        bones: setup.iter().map(|b| b.name.clone()).collect(),
        enabled: false,
        setup,
        poses: vec![],
    }
}
#[derive(Component)]
pub struct RigRoot(pub u64);
#[allow(clippy::too_many_arguments)]
pub fn apply_pose(
    state: Res<crate::state::EditorState>,
    roots: Query<(Entity, &RigRoot)>,
    children: Query<&Children>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    globals: Query<&GlobalTransform>,
    mut transforms: Query<&mut Transform>,
) {
    for (root, id) in &roots {
        let Some(rig) = state
            .active_scene()
            .entity(id.0)
            .and_then(|e| e.ragdoll.as_ref())
            .filter(|r| r.enabled)
        else {
            continue;
        };
        for child in children.iter_descendants(root) {
            if let Ok(name) = names.get(child)
                && let Some(index) = rig.bones.iter().position(|n| n == name.as_str())
                && let Some(pose) = state.render_ragdoll_pose(id.0, index)
            {
                let world = Mat4::from_scale_rotation_translation(
                    pose.scale,
                    pose.rotation_quat(),
                    pose.position,
                );
                let parent = parents
                    .get(child)
                    .ok()
                    .and_then(|p| globals.get(p.parent()).ok())
                    .map(|t| t.to_matrix())
                    .unwrap_or(Mat4::IDENTITY);
                if let Ok(mut t) = transforms.get_mut(child) {
                    *t = Transform::from_matrix(parent.inverse() * world);
                }
            }
        }
    }
}
