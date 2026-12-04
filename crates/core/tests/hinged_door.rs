use tdark_core::{
    math::Vec3,
    physics::Physics,
    scene::{BodyKind, Joint, Primitive, RigidBody, Scene, SceneEntity},
};

#[test]
fn hinged_body_settles_without_fighting_its_connected_post_or_floor() {
    let mut scene = Scene::new(&Default::default());
    scene.entities.clear();
    let mut post = SceneEntity::primitive(Primitive::Cube, Vec3::new(-5., 1.5, 2.));
    post.transform.scale = Vec3::new(0.2, 3., 0.2);
    let connected = post.id;
    let mut door = SceneEntity::primitive(Primitive::Cube, Vec3::new(-4., 1.58, 2.));
    door.transform.scale = Vec3::new(2., 3., 0.15);
    door.body = BodyKind::Dynamic;
    door.rigid_body = Some(RigidBody {
        mass_kg: 30.,
        angular_damping: 0.8,
        ..Default::default()
    });
    door.joint = Some(Joint {
        connected,
        local_anchor: Vec3::new(-1., 0., 0.),
        other_anchor: Vec3::new(0., 0.08, 0.),
        limits: [-1.4, 1.4],
    });
    let door_id = door.id;
    scene.entities.extend([post, door]);
    let mut physics = Physics::new(&scene);
    let mut peak_speed = 0_f32;
    for tick in 0..600 {
        physics.step();
        if tick > 480 {
            let body = physics
                .bodies
                .iter()
                .find(|(_, body)| body.user_data == door_id as u128)
                .unwrap()
                .1;
            peak_speed = peak_speed
                .max(body.linvel().norm())
                .max(body.angvel().norm());
        }
    }
    physics.sync(&mut scene);
    assert!(peak_speed < 0.002, "door keeps vibrating: {peak_speed}");
    assert!((scene.world_position(door_id).y - 1.58).abs() < 0.002);
}
