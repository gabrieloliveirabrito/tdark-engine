mod support;
use glam::{Quat, Vec3};
use tdark_core::{
    physics::{FIXED_DT, Physics, QueryOptions},
    scene::{BodyKind, NavigationAgent, Primitive, Scene, SceneEntity},
    simulation::{InputFrame, SceneEdit, Simulation},
    terrain::TileId,
};

#[test]
fn physics_interpolation_preserves_authority_and_pause() {
    let mut scene = Scene::new(&Default::default());
    let mut cube = SceneEntity::primitive(Primitive::Cube, Vec3::new(4., 5., 0.));
    cube.body = BodyKind::Dynamic;
    let id = cube.id;
    scene.entities.push(cube);
    let mut sim = Simulation::new(scene);
    sim.advance(FIXED_DT * 1.5, &InputFrame::default());
    let snapshot = sim.snapshot();
    assert_eq!(snapshot.metrics.tick, 1);
    assert!((snapshot.interpolation_alpha - 0.5).abs() < 0.0001);
    let actual = snapshot.scene.entity(id).unwrap().transform.position;
    let smooth = snapshot
        .transform(id, snapshot.interpolation_alpha)
        .unwrap()
        .position;
    assert!(actual.y < 5.);
    assert!((smooth.y - (5. + actual.y) * 0.5).abs() < 0.0001);
    assert_eq!(sim.scene.entity(id).unwrap().transform.position, actual);
    sim.advance(
        0.2,
        &InputFrame {
            paused: true,
            sequence: 1,
            ..Default::default()
        },
    );
    let paused = sim.snapshot();
    assert!(paused.paused);
    assert_eq!(paused.metrics.tick, 1);
    assert_eq!(paused.interpolation_alpha, snapshot.interpolation_alpha);
    assert_eq!(
        paused
            .transform(id, paused.interpolation_alpha)
            .unwrap()
            .position,
        smooth
    );
    assert!(paused.sample_sequence > snapshot.sample_sequence);
}
#[test]
fn short_input_edges_survive_substep_frames_and_are_not_replayed() {
    let mut sim = Simulation::new(Scene::new(&Default::default()));
    let id = sim.scene.entities[1].id;
    for i in 0..90 {
        sim.advance(
            FIXED_DT,
            &InputFrame {
                sequence: i,
                ..Default::default()
            },
        );
    }
    assert!(sim.physics.grounded[&id]);
    let tick = sim.metrics.tick;
    sim.advance(
        FIXED_DT * 0.2,
        &InputFrame {
            jump: true,
            sequence: 100,
            ..Default::default()
        },
    );
    assert_eq!(sim.metrics.tick, tick);
    sim.advance(
        FIXED_DT * 0.8,
        &InputFrame {
            sequence: 101,
            ..Default::default()
        },
    );
    assert!(sim.scene.entity(id).unwrap().velocity.y > 4.);
    let held = InputFrame {
        sequence: 102,
        jump: true,
        ..Default::default()
    };
    for _ in 0..180 {
        sim.advance(FIXED_DT, &held);
    }
    assert!(sim.physics.grounded[&id]);
    assert!(sim.scene.entity(id).unwrap().transform.position.y < 1.1);
}
#[test]
fn terrain_rebake_keeps_bodies_velocity_and_unaffected_colliders() {
    let mut scene = support::physics_scene();
    let dynamic = scene
        .entities
        .iter()
        .find(|e| e.name == "Caixa empurrável")
        .unwrap()
        .id;
    let mut physics = Physics::new(&scene);
    physics.impulse(dynamic, Vec3::X * 2.);
    for _ in 0..10 {
        physics.step();
    }
    let stable = physics.terrain.tiles[&TileId { x: 3, z: 3 }].clone();
    let before = physics
        .bodies
        .iter()
        .find(|(_, b)| b.user_data == dynamic as u128)
        .map(|(h, b)| (h, *b.linvel()))
        .unwrap();
    let joints = scene.entities.iter().filter(|e| e.joint.is_some()).count();
    assert_eq!(joints, 1);
    scene.terrain.heights[33 + 1] = 2.;
    let delta = physics.update_terrain(&scene.terrain);
    assert_eq!(delta.rebuilt, vec![TileId { x: 0, z: 0 }]);
    assert!(std::sync::Arc::ptr_eq(
        &stable,
        &physics.terrain.tiles[&TileId { x: 3, z: 3 }]
    ));
    let after = physics
        .bodies
        .iter()
        .find(|(_, b)| b.user_data == dynamic as u128)
        .map(|(h, b)| (h, *b.linvel()))
        .unwrap();
    assert_eq!(before, after);
    let hit = physics
        .raycast(
            Vec3::new(-14.75, 10., -14.75),
            -Vec3::Y,
            20.,
            QueryOptions::default(),
        )
        .unwrap();
    assert!((hit.point.y - scene.terrain.height(-14.75, -14.75)).abs() < 0.0001);
    for _ in 0..30 {
        physics.step();
    } // Existing joints/islands must remain valid after the edit.
}
#[test]
fn physics_uses_full_hierarchy_and_yxz_rotation() {
    let mut scene = Scene::new(&Default::default());
    scene.entities.clear();
    let mut parent = SceneEntity::primitive(Primitive::Cube, Vec3::new(4., 3., 2.));
    parent.collider = None;
    parent.mesh = None;
    parent.transform.rotation = Vec3::new(21., 37., 13.);
    let parent_id = parent.id;
    scene.entities.push(parent);
    let mut child = SceneEntity::primitive(Primitive::Cube, Vec3::new(1., 2., 3.));
    child.body = BodyKind::Dynamic;
    child.parent = Some(parent_id);
    child.transform.rotation = Vec3::new(31., -17., 43.);
    let id = child.id;
    let original = child.transform.clone();
    scene.entities.push(child);
    let expected = scene.world_matrix(id);
    let physics = Physics::new(&scene);
    let body = physics
        .bodies
        .iter()
        .find(|(_, b)| b.user_data == id as u128)
        .unwrap()
        .1;
    let q = body.rotation();
    let actual_q = Quat::from_xyzw(q.i, q.j, q.k, q.w);
    let (_, expected_q, p) = expected.to_scale_rotation_translation();
    assert!(actual_q.dot(expected_q).abs() > 0.99999);
    assert!(
        (Vec3::new(
            body.translation().x,
            body.translation().y,
            body.translation().z
        ) - p)
            .length()
            < 0.0001
    );
    physics.sync(&mut scene);
    let actual = &scene.entity(id).unwrap().transform;
    assert!(actual.rotation_quat().dot(original.rotation_quat()).abs() > 0.99999);
    assert!(actual.position.distance(original.position) < 0.0001);
}
#[test]
fn edited_objects_do_not_rewind_other_runtime_objects_and_errors_recover() {
    let mut scene = support::physics_scene();
    scene.environment.automatic = true;
    let mut sim = Simulation::new(scene.clone());
    sim.advance(
        0.2,
        &InputFrame {
            direction: Vec3::X,
            ..Default::default()
        },
    );
    let before = sim.scene.clone();
    let tick = sim.metrics.tick;
    let cube = scene
        .entities
        .iter_mut()
        .find(|e| e.name == "Cubo")
        .unwrap();
    cube.mesh.as_mut().unwrap().color = [1., 0., 0.];
    let id = cube.id;
    // The editor computes its delta against the snapshot it actually displayed.
    let mut displayed = before.clone();
    displayed
        .entities
        .iter_mut()
        .find(|e| e.id == id)
        .unwrap()
        .mesh
        .as_mut()
        .unwrap()
        .color = [1., 0., 0.];
    let edit = SceneEdit::between(1, &before, &displayed);
    assert_eq!(edit.entities.len(), 1);
    sim.apply_edit(edit).unwrap();
    assert_eq!(sim.metrics.tick, tick);
    let player = before.entities.iter().find(|e| e.name == "Living").unwrap();
    assert_eq!(
        sim.scene.entity(player.id).unwrap().transform,
        player.transform
    );
    assert_eq!(sim.scene.environment, before.environment);
    let mut invalid = sim.scene.entity(id).unwrap().clone();
    invalid.transform.scale = Vec3::ZERO;
    assert!(
        sim.apply_edit(SceneEdit {
            sequence: 2,
            entities: vec![invalid],
            ..Default::default()
        })
        .is_err()
    );
    assert!(sim.scene.validate().is_ok());
    assert!(sim.snapshot().edit_error.is_some());
    sim.apply_edit(SceneEdit {
        sequence: 3,
        ..Default::default()
    })
    .unwrap();
    assert!(sim.snapshot().edit_error.is_none());
    sim.advance(
        FIXED_DT,
        &InputFrame {
            sequence: 2,
            ..Default::default()
        },
    );
    assert!(sim.metrics.tick > tick);
}
#[test]
fn agents_stop_at_unreachable_targets_and_replan_when_obstacle_moves() {
    let mut scene = Scene::new(&Default::default());
    scene.entities[1].transform.position = Vec3::new(4., 1., 0.);
    let player = scene.entities[1].id;
    let mut agent = SceneEntity::living();
    agent.name = "Follower".into();
    agent.transform.position = Vec3::new(-4., 1., 0.);
    agent.camera = None;
    agent.navigation = Some(NavigationAgent {
        target: Some(player),
        speed: 2.,
        patrol: vec![],
        patrol_index: 0,
    });
    let id = agent.id;
    scene.entities.push(agent);
    let mut wall = SceneEntity::primitive(Primitive::Cube, Vec3::new(0., 2., 0.));
    wall.transform.scale = Vec3::new(1., 4., 32.);
    let wall_id = wall.id;
    scene.entities.push(wall);
    let mut sim = Simulation::new(scene);
    for _ in 0..30 {
        sim.tick(&InputFrame::default());
    }
    assert!((sim.scene.entity(id).unwrap().transform.position.x + 4.).abs() < 0.1);
    assert_eq!(sim.metrics.routes_rebuilt, 1);
    let mut wall = sim.scene.entity(wall_id).unwrap().clone();
    wall.transform.position.z = 20.;
    sim.apply_edit(SceneEdit {
        sequence: 1,
        entities: vec![wall],
        ..Default::default()
    })
    .unwrap();
    for _ in 0..60 {
        sim.tick(&InputFrame::default());
    }
    assert!(sim.scene.entity(id).unwrap().transform.position.x > -3.);
    assert!(sim.metrics.routes_rebuilt >= 2);
}

#[test]
fn pending_property_edits_merge_without_capturing_ongoing_physics_motion() {
    let initial = support::physics_scene();
    let id = initial
        .entities
        .iter()
        .find(|e| e.name == "Caixa empurrável")
        .unwrap()
        .id;
    let mut first = initial.clone();
    first
        .entities
        .iter_mut()
        .find(|e| e.id == id)
        .unwrap()
        .mesh
        .as_mut()
        .unwrap()
        .color = [1., 0., 0.];
    let mut pending = SceneEdit::between(1, &initial, &first);
    let mut received = initial.clone();
    received
        .entities
        .iter_mut()
        .find(|e| e.id == id)
        .unwrap()
        .transform
        .position
        .x = 7.;
    let mut displayed = received.clone();
    pending.apply(&mut displayed).unwrap();
    assert_eq!(displayed.entity(id).unwrap().transform.position.x, 7.);
    displayed
        .entities
        .iter_mut()
        .find(|e| e.id == id)
        .unwrap()
        .mesh
        .as_mut()
        .unwrap()
        .roughness = 0.9;
    pending
        .merge(SceneEdit::between(2, &received, &displayed))
        .unwrap();
    received
        .entities
        .iter_mut()
        .find(|e| e.id == id)
        .unwrap()
        .transform
        .position
        .x = 9.;
    pending.apply(&mut received).unwrap();
    let e = received.entity(id).unwrap();
    assert_eq!(e.transform.position.x, 9.);
    assert_eq!(e.mesh.as_ref().unwrap().color, [1., 0., 0.]);
    assert_eq!(e.mesh.as_ref().unwrap().roughness, 0.9);
}
#[test]
fn editing_one_actor_reuses_the_other_body_and_terrain_tiles() {
    let before = support::physics_scene();
    let id = before
        .entities
        .iter()
        .find(|e| e.name == "Cubo")
        .unwrap()
        .id;
    let other = before
        .entities
        .iter()
        .find(|e| e.name == "Caixa empurrável")
        .unwrap()
        .id;
    let mut physics = Physics::new(&before);
    let handle = physics
        .bodies
        .iter()
        .find(|(_, body)| body.user_data == other as u128)
        .unwrap()
        .0;
    let tile = physics.terrain.tiles[&TileId { x: 3, z: 3 }].clone();
    let mut after = before.clone();
    after
        .entities
        .iter_mut()
        .find(|e| e.id == id)
        .unwrap()
        .transform
        .scale
        .y = 3.;
    let changed = physics.reconcile(&before, &after);
    assert_eq!(changed, vec![id]);
    assert!(physics.bodies.get(handle).is_some());
    assert!(std::sync::Arc::ptr_eq(
        &tile,
        &physics.terrain.tiles[&TileId { x: 3, z: 3 }]
    ));
    let mut appearance = after.clone();
    appearance
        .entities
        .iter_mut()
        .find(|e| e.id == id)
        .unwrap()
        .mesh
        .as_mut()
        .unwrap()
        .color = [1., 0., 0.];
    assert!(physics.reconcile(&after, &appearance).is_empty());
    for _ in 0..60 {
        physics.step();
    }
}
#[test]
fn serialised_input_edges_arrive_even_after_the_pressed_frame_was_coalesced() {
    let mut sim = Simulation::new(Scene::new(&Default::default()));
    let id = sim.scene.entities[1].id;
    for i in 0..90 {
        sim.advance(
            FIXED_DT,
            &InputFrame {
                sequence: i,
                ..Default::default()
            },
        );
    }
    sim.advance(
        FIXED_DT,
        &InputFrame {
            sequence: 100,
            jump: false,
            jump_serial: 1,
            ..Default::default()
        },
    );
    assert!(sim.scene.entity(id).unwrap().velocity.y > 4.);
    for i in 101..280 {
        sim.advance(
            FIXED_DT,
            &InputFrame {
                sequence: i,
                jump_serial: 1,
                ..Default::default()
            },
        );
    }
    assert!(sim.physics.grounded[&id]);
    assert!(sim.scene.entity(id).unwrap().transform.position.y < 1.1);
}
