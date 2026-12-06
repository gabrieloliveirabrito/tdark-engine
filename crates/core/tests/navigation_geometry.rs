use glam::Vec3;
use tdark_core::{
    navigation::{NavMesh, NavigationSettings},
    physics::{Physics, QueryOptions},
    scene::{BodyKind, NavigationAgent, Primitive, Scene, SceneEntity, Terrain},
};
fn empty() -> Scene {
    let mut s = Scene::new(&Default::default());
    s.entities.clear();
    s
}
#[test]
fn turning_a_character_does_not_rebake_the_static_navigation_mesh() {
    let mut scene = empty();
    let mut agent = SceneEntity::living();
    agent.navigation = Some(NavigationAgent {
        target: None,
        speed: 2.,
        patrol: vec![],
        patrol_index: 0,
    });
    agent.transform.scale = Vec3::new(0.7, 1.8, 0.7);
    let id = agent.id;
    scene.entities.push(agent);
    let terrain = tdark_core::terrain::TerrainBake::build(&scene.terrain);
    let mut nav = NavMesh::build(&scene);
    let revision = nav.revision;
    for angle in [1., 17., 45., 73., 91., 137., 179.] {
        scene
            .entities
            .iter_mut()
            .find(|e| e.id == id)
            .unwrap()
            .transform
            .rotation
            .y = angle;
        assert!(
            nav.update(&scene, &terrain).is_empty(),
            "rebaked at {angle} degrees"
        );
        assert_eq!(nav.revision, revision);
    }
    scene
        .entities
        .iter_mut()
        .find(|e| e.id == id)
        .unwrap()
        .transform
        .scale *= 1.2;
    assert!(
        !nav.update(&scene, &terrain).is_empty(),
        "real size edits must still rebake"
    );
}
#[test]
fn disabling_and_respawning_an_agent_preserves_static_navigation() {
    let mut scene = empty();
    let mut agent = SceneEntity::living();
    agent.transform.scale = Vec3::new(0.7, 1.8, 0.7);
    agent.navigation = Some(NavigationAgent {
        target: None,
        speed: 2.,
        patrol: vec![],
        patrol_index: 0,
    });
    scene.entities.push(agent);
    let terrain = tdark_core::terrain::TerrainBake::build(&scene.terrain);
    let mut nav = NavMesh::build(&scene);
    let revision = nav.revision;
    for enabled in [false, true, false, true] {
        scene.entities[0].enabled = enabled;
        assert!(nav.update(&scene, &terrain).is_empty());
        assert_eq!(nav.revision, revision);
    }
    scene.entities.clear();
    assert!(
        !nav.update(&scene, &terrain).is_empty(),
        "removing an agent definition still updates capabilities"
    );
}
#[test]
fn narrow_portals_respect_the_configured_and_actual_agent_radius() {
    let mut s = empty();
    for z in [-8.15, 8.15] {
        let mut wall = SceneEntity::primitive(Primitive::Cube, Vec3::new(0., 2., z));
        wall.transform.scale = Vec3::new(1., 4., 15.7);
        s.entities.push(wall);
    }
    let from = Vec3::new(-4., 0., 0.);
    let to = Vec3::new(4., 0., 0.);
    assert!(NavMesh::build(&s).path(from, to).is_none());
    let small = NavMesh::with_settings(
        &s,
        NavigationSettings {
            radius: 0.2,
            ..Default::default()
        },
    );
    assert!(small.path(from, to).is_some());
    let mut agent = SceneEntity::living();
    agent.navigation = Some(NavigationAgent {
        target: None,
        speed: 2.,
        patrol: vec![],
        patrol_index: 0,
    });
    agent.transform.scale = Vec3::new(1.4, 1.8, 1.4);
    s.entities.push(agent);
    let nav = NavMesh::build(&s);
    assert!(nav.settings.radius >= 0.72);
    assert!(nav.path(from, to).is_none());
}
#[test]
fn route_elevations_follow_the_triangle_surface_over_a_ridge() {
    let mut s = empty();
    for z in 0..=32 {
        for x in 0..=32 {
            s.terrain.heights[z * 33 + x] = (1. - (x as f32 - 16.).abs() * 0.1).max(0.);
        }
    }
    let nav = NavMesh::build(&s);
    let path = nav
        .path(Vec3::new(-12., 0., 0.13), Vec3::new(12., 0., 0.17))
        .unwrap();
    assert!(path.points.iter().any(|p| p.y > 0.99));
    for pair in path.points.windows(2) {
        for i in 0..=20 {
            let p = pair[0].lerp(pair[1], i as f32 / 20.);
            assert!(
                (p.y - s.terrain.height(p.x, p.z)).abs() < 0.001,
                "path leaves the surface: {p}"
            );
        }
    }
}
#[test]
fn rendering_height_queries_and_collisions_share_the_same_saddle_triangulation() {
    let mut s = empty();
    s.terrain = Terrain {
        size: 2,
        heights: vec![0., 2., 0., 2., 0., 2., 0., 2., 0.],
        revision: 0,
        holes: Default::default(),
        paint: Default::default(),
    };
    let p = Physics::new(&s);
    assert!((s.terrain.height(-0.5, -0.5) - 2.).abs() < 0.001);
    for x in [-0.9, -0.65, -0.3, 0.2, 0.7] {
        for z in [-0.8, -0.25, 0.15, 0.6] {
            let hit = p
                .raycast(Vec3::new(x, 5., z), -Vec3::Y, 10., QueryOptions::default())
                .unwrap();
            assert!((hit.point.y - s.terrain.height(x, z)).abs() < 0.001);
        }
    }
}
#[test]
fn local_avoidance_chooses_separating_velocities_on_a_collision_course() {
    let mut s = empty();
    let mut a = SceneEntity::living();
    a.transform.position = Vec3::new(-1.1, 0.9, 0.);
    a.velocity = Vec3::X * 2.;
    let a_id = a.id;
    let mut b = SceneEntity::living();
    b.transform.position = Vec3::new(1.1, 0.9, 0.);
    b.velocity = -Vec3::X * 2.;
    let b_id = b.id;
    s.entities.extend([a, b]);
    let nav = NavMesh::build(&s);
    let av = nav.avoid(&s, a_id, Vec3::X * 2.);
    let bv = nav.avoid(&s, b_id, -Vec3::X * 2.);
    assert!(av.length() <= 2.001 && bv.length() <= 2.001);
    for i in 0..=80 {
        let t = i as f32 / 100.;
        let a = s.world_position(a_id) + av * t;
        let b = s.world_position(b_id) + bv * t;
        assert!((a - b).with_y(0.).length() >= 0.64);
    }
}
#[test]
fn query_filters_include_sensors_only_on_request_and_return_sorted_hits() {
    let mut s = empty();
    for (z, sensor, layer) in [(0., true, 2), (2., false, 4), (4., false, 4)] {
        let mut e = SceneEntity::primitive(Primitive::Cube, Vec3::new(0., 2., z));
        let c = e.collider.as_mut().unwrap();
        c.sensor = sensor;
        c.layer = layer;
        e.body = BodyKind::Fixed;
        s.entities.push(e);
    }
    let p = Physics::new(&s);
    let origin = Vec3::new(0., 2., -4.);
    let hits = p.raycast_all(
        origin,
        Vec3::Z,
        10.,
        QueryOptions {
            layers: 6,
            sensors: true,
            ignore: None,
        },
    );
    assert_eq!(hits.len(), 3);
    assert!(hits.windows(2).all(|h| h[0].distance < h[1].distance));
    assert_eq!(
        p.raycast(origin, Vec3::Z, 10., QueryOptions::default())
            .unwrap()
            .entity,
        s.entities[1].id
    );
    let hit = p
        .raycast(
            origin,
            Vec3::Z,
            10.,
            QueryOptions {
                layers: 4,
                sensors: false,
                ignore: Some(s.entities[1].id),
            },
        )
        .unwrap();
    assert_eq!(hit.entity, s.entities[2].id);
    assert!(
        p.overlap(Vec3::new(0., 2., 0.), 0.2, 0., QueryOptions::default())
            .is_empty()
    );
    assert_eq!(
        p.overlap(
            Vec3::new(0., 2., 0.),
            0.2,
            0.,
            QueryOptions {
                sensors: true,
                ..Default::default()
            }
        ),
        vec![s.entities[0].id]
    );
}

#[test]
fn an_agent_larger_than_the_terrain_never_gets_a_false_path() {
    let scene = empty();
    let nav = NavMesh::with_settings(
        &scene,
        NavigationSettings {
            radius: 20.,
            ..Default::default()
        },
    );
    assert_eq!(nav.polygon_count(), 0);
    assert!(nav.path(Vec3::ZERO, Vec3::X).is_none());
    assert!(!nav.warnings.is_empty());
}
