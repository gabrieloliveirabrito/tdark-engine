//! Resolve authored bone sockets after animation, before transform propagation.
use crate::{state::EditorState, view::RenderCache};
use bevy::{prelude::*, transform::helper::TransformHelper};

pub fn update(
    state: Res<EditorState>,
    cache: Res<RenderCache>,
    children: Query<&Children>,
    names: Query<&Name>,
    mut transforms: ParamSet<(TransformHelper, Query<&mut Transform>)>,
) {
    let mut updates = Vec::new();
    for object in &state.active_scene().entities {
        let Some(socket) = &object.bone_socket else {
            continue;
        };
        let Some((object_entity, _)) = cache.objects.get(&object.id) else {
            continue;
        };
        let Some((rig, _)) = cache.objects.get(&socket.rig) else {
            continue;
        };
        let Some(bone) = children.iter_descendants(*rig).find(|entity| {
            names
                .get(*entity)
                .is_ok_and(|name| name.as_str() == socket.bone)
        }) else {
            continue;
        };
        let Ok(global) = transforms.p0().compute_global_transform(bone) else {
            continue;
        };
        let offset = &object.transform;
        let local = Mat4::from_scale_rotation_translation(
            offset.scale,
            offset.rotation_quat(),
            offset.position,
        );
        updates.push((
            *object_entity,
            Transform::from_matrix(global.to_matrix() * local),
        ));
    }
    let mut query = transforms.p1();
    for (entity, transform) in updates {
        if let Ok(mut current) = query.get_mut(entity) {
            current.set_if_neq(transform);
        }
    }
}
