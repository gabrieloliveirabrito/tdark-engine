use bevy::prelude::*;
use tdark_core::{
    scene::{EntityId, Perspective, Scene},
    simulation::Snapshot,
};

pub(crate) fn view_rotation(yaw: f32, pitch: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, yaw, -pitch, 0.)
}

pub(crate) fn matrix(
    scene: &Scene,
    snapshot: &Snapshot,
    id: EntityId,
    alpha: f32,
    yaw: f32,
    pitch: f32,
    third_person: bool,
) -> Mat4 {
    fn walk(
        scene: &Scene,
        snapshot: &Snapshot,
        id: EntityId,
        alpha: f32,
        look: Quat,
        third_person: bool,
        depth: usize,
    ) -> Mat4 {
        let Some(entity) = scene.entity(id) else {
            return Mat4::IDENTITY;
        };
        if depth > 64 {
            return snapshot.world_matrix(id, alpha);
        }
        let transform = snapshot
            .transform(id, alpha)
            .unwrap_or_else(|| entity.transform.clone());
        let local = Mat4::from_scale_rotation_translation(
            transform.scale,
            transform.rotation_quat(),
            transform.position,
        );
        if let Some(anchor) = &entity.camera_anchor
            && let Some(camera) = scene
                .entity(anchor.camera)
                .and_then(|owner| owner.camera.as_ref())
            && (camera.mode == Perspective::First
                || (camera.mode == Perspective::Toggle && !third_person))
        {
            let eye = snapshot
                .world_matrix(anchor.camera, alpha)
                .transform_point3(Vec3::ZERO)
                + Vec3::Y * 0.65;
            return Mat4::from_rotation_translation(look, eye) * local;
        }
        entity
            .parent
            .map(|parent| {
                walk(
                    scene,
                    snapshot,
                    parent,
                    alpha,
                    look,
                    third_person,
                    depth + 1,
                )
            })
            .unwrap_or(Mat4::IDENTITY)
            * local
    }
    walk(
        scene,
        snapshot,
        id,
        alpha,
        view_rotation(yaw, pitch),
        third_person,
        0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tdark_core::scene::{CameraAnchor, Primitive, SceneEntity};

    #[test]
    fn camera_anchor_keeps_viewmodel_stable_across_sideways_look_and_angle_wrap() {
        let mut scene = Scene::new(&Default::default());
        let player = scene
            .entities
            .iter_mut()
            .find(|entity| entity.camera.is_some())
            .unwrap();
        player.camera.as_mut().unwrap().mode = Perspective::First;
        let owner = player.id;
        let eye = scene.world_position(owner) + Vec3::Y * 0.65;
        let mut item = SceneEntity::primitive(Primitive::Cube, Vec3::new(0.2, -0.2, -0.6));
        item.camera_anchor = Some(CameraAnchor { camera: owner });
        item.parent = Some(owner);
        let id = item.id;
        scene.entities.push(item);
        let snapshot = Snapshot::initial(scene.clone());
        for yaw in [-3.15, -1., 0., 1., 3.15] {
            let view = Mat4::from_rotation_translation(view_rotation(yaw, 0.4), eye);
            for alpha in [0., 0.5, 1.] {
                let relative =
                    view.inverse() * matrix(&scene, &snapshot, id, alpha, yaw, 0.4, false);
                assert!(
                    relative
                        .transform_point3(Vec3::ZERO)
                        .abs_diff_eq(Vec3::new(0.2, -0.2, -0.6), 0.0001)
                );
            }
        }
    }
}
