//! Synthetic fixtures for engine contracts, independent of every game project.
use tdark_core::{
    math::Vec3,
    scene::{BodyKind, Joint, Primitive, Scene, SceneEntity},
};
pub fn physics_scene() -> Scene {
    let mut scene = Scene::new(&Default::default());
    let mut fixed = SceneEntity::primitive(Primitive::Cube, Vec3::new(-6., 1., -4.));
    fixed.name = "Cubo".into();
    scene.entities.push(fixed);
    let mut body = SceneEntity::primitive(Primitive::Cube, Vec3::new(2., 2., 1.));
    body.name = "Caixa empurrável".into();
    body.body = BodyKind::Dynamic;
    scene.entities.push(body);
    let hinge = SceneEntity::primitive(Primitive::Cube, Vec3::new(-5., 1.5, 2.));
    let connected = hinge.id;
    scene.entities.push(hinge);
    let mut linked = SceneEntity::primitive(Primitive::Cube, Vec3::new(-4., 1.5, 2.));
    linked.body = BodyKind::Dynamic;
    linked.joint = Some(Joint {
        connected,
        local_anchor: Vec3::new(-1., 0., 0.),
        other_anchor: Vec3::ZERO,
        limits: [-1.4, 1.4],
    });
    scene.entities.push(linked);
    scene
}
