use glam::Vec3;
use std::collections::BTreeMap;
use tdark_core::{
    scene::{Primitive, Scene, SceneEntity},
    simulation::{Snapshot, SnapshotDelta},
    surface::{SurfaceIndex, SurfaceMesh, SurfaceRef},
    vegetation::{self, Rejection, VegetationCell, VegetationLayer, VegetationSpecies},
};

fn empty() -> Scene {
    let mut scene = Scene::new(&Default::default());
    scene.entities.clear();
    scene
}

fn floor(id: u64, y: f32) -> SceneEntity {
    let mut entity = SceneEntity::primitive(Primitive::Cube, Vec3::ZERO);
    entity.id = id;
    entity.mesh = None;
    entity.collider = None;
    entity.surface_mesh = Some(SurfaceMesh {
        vertices: vec![
            Vec3::new(-2., y, -2.),
            Vec3::new(-2., y, 2.),
            Vec3::new(2., y, 2.),
            Vec3::new(2., y, -2.),
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        plantable: true,
        interior: true,
        ..Default::default()
    });
    entity
}

#[test]
fn a_low_open_valley_accepts_trees_but_a_hole_under_the_root_does_not() {
    let mut scene = empty();
    scene.terrain.heights.fill(-3.);
    let world = SurfaceIndex::build(&scene);
    let tree = VegetationSpecies {
        root_radius: 0.3,
        clearance_radius: 0.8,
        height: 5.,
        ..Default::default()
    };
    let hit = world
        .support(&scene, &SurfaceRef::Terrain, Vec3::new(-0.1, -3., 0.5), 0.1)
        .unwrap();
    assert!(vegetation::validate_placement(&scene, &world, &tree, &hit, 1.).is_ok());
    scene.terrain.holes.insert(16 * 32 + 16);
    assert_eq!(
        vegetation::validate_placement(&scene, &world, &tree, &hit, 1.),
        Err(Rejection::Edge)
    );
}

#[test]
fn cave_floor_requires_permission_and_enough_height_for_the_species() {
    let mut scene = empty();
    scene.terrain.heights.fill(-10.);
    scene.entities = vec![floor(100, 0.), floor(101, 2.)];
    let world = SurfaceIndex::build(&scene);
    let hit = world
        .support(&scene, &SurfaceRef::Mesh(100), Vec3::ZERO, 0.1)
        .unwrap();
    let mut grass = VegetationSpecies::default();
    assert_eq!(
        vegetation::validate_placement(&scene, &world, &grass, &hit, 1.),
        Err(Rejection::Interior)
    );
    grass.allow_interior = true;
    assert!(vegetation::validate_placement(&scene, &world, &grass, &hit, 1.).is_ok());
    grass.height = 4.;
    assert_eq!(
        vegetation::validate_placement(&scene, &world, &grass, &hit, 1.),
        Err(Rejection::Obstructed)
    );
}

#[test]
fn a_small_mesh_gap_inside_the_root_is_rejected_between_support_probes() {
    let mut scene = empty();
    scene.terrain.heights.fill(-10.);
    let mut entity = floor(100, 0.);
    let mesh = entity.surface_mesh.as_mut().unwrap();
    mesh.vertices.clear();
    mesh.triangles.clear();
    for z in [-2., 0.2, 0.24, 2.] {
        for x in [-2., 0.2, 0.24, 2.] {
            mesh.vertices.push(Vec3::new(x, 0., z));
        }
    }
    for z in 0..3 {
        for x in 0..3 {
            if (x, z) == (1, 1) {
                continue;
            }
            let a = z * 4 + x;
            mesh.triangles
                .extend([[a, a + 4, a + 5], [a, a + 5, a + 1]]);
        }
    }
    scene.entities.push(entity);
    let world = SurfaceIndex::build(&scene);
    let hit = world
        .support(&scene, &SurfaceRef::Mesh(100), Vec3::ZERO, 0.1)
        .unwrap();
    let tree = VegetationSpecies {
        root_radius: 0.6,
        edge_distance: 0.,
        allow_interior: true,
        ..Default::default()
    };
    assert_eq!(
        vegetation::validate_placement(&scene, &world, &tree, &hit, 1.),
        Err(Rejection::Support)
    );
}

#[test]
fn brush_visibility_and_reprojection_do_not_jump_between_overlapping_floors() {
    let mut scene = empty();
    scene.terrain.heights.fill(-10.);
    scene.entities = vec![floor(100, 0.), floor(101, 4.)];
    let world = SurfaceIndex::build(&scene);
    let hit = world
        .raycast(&scene, Vec3::new(0., 10., 0.), -Vec3::Y, 20., None)
        .unwrap();
    assert_eq!(hit.surface, SurfaceRef::Mesh(101));
    assert!(
        world
            .support(&scene, &SurfaceRef::Mesh(100), hit.position, 0.15)
            .is_none()
    );
    let mut layer = VegetationLayer {
        surface: SurfaceRef::Mesh(100),
        ..Default::default()
    };
    let lower = world
        .support(&scene, &layer.surface, Vec3::ZERO, 0.15)
        .unwrap();
    vegetation::paint_filtered(&mut layer, &lower, 1., 3., false, |point| {
        world
            .raycast(
                &scene,
                Vec3::new(0., 10., 0.),
                point - Vec3::new(0., 10., 0.),
                20.,
                None,
            )
            .is_some_and(|visible| visible.surface == lower.surface)
    });
    assert!(layer.cells.is_empty());
}

#[test]
fn recipe_regeneration_is_deterministic_and_revalidates_new_holes() {
    let mut scene = empty();
    let world = SurfaceIndex::build(&scene);
    let layer = VegetationLayer {
        species: vec![VegetationSpecies::default()],
        ..Default::default()
    };
    let cell = VegetationCell {
        x: 0,
        z: 0,
        reference_height: 0.,
        density: 12.,
        reference_normal: Vec3::Y,
        allowed_candidates: u64::MAX,
    };
    let a = vegetation::generate_cell(&scene, &world, &layer, &cell, &mut BTreeMap::new());
    let b = vegetation::generate_cell(&scene, &world, &layer, &cell, &mut BTreeMap::new());
    assert!(!a.is_empty());
    assert_eq!(
        a.iter().map(|i| (i.position, i.random)).collect::<Vec<_>>(),
        b.iter().map(|i| (i.position, i.random)).collect::<Vec<_>>()
    );
    scene.terrain.holes.insert(16 * 32 + 16);
    assert!(
        vegetation::generate_cell(&scene, &world, &layer, &cell, &mut BTreeMap::new()).is_empty()
    );
}

#[test]
fn wind_transition_uses_simulation_time_and_pausing_freezes_it() {
    let mut scene = empty();
    let mut target = scene.environment.wind.clone();
    target.velocity = Vec3::new(8., 0., 0.);
    scene
        .environment
        .transition_wind(target.clone(), 2.)
        .unwrap();
    scene.environment.tick(1., true);
    assert_eq!(scene.environment.wind_seconds, 0.);
    scene.environment.tick(1., false);
    assert!(scene.environment.wind.velocity.x < target.velocity.x);
    scene.environment.tick(1., false);
    assert_eq!(scene.environment.wind, target);
    assert!(scene.environment.wind_transition.is_none());
}

#[test]
fn snapshot_delta_preserves_static_recipes_and_transfers_runtime_edits() {
    let mut before = empty();
    before.entities.push(floor(100, 0.));
    before.vegetation.push(VegetationLayer::default());
    let mut after = Snapshot::initial(before.clone());
    after.scene.entities[0].transform.position.x = 3.;
    after.scene.environment.wind.velocity.x = 7.;
    after.scene.name = "Runtime".into();
    after.scene.warnings.push("Aviso do jogo".into());
    after.metrics.tick = 60;
    let delta = SnapshotDelta::between(&before, &after);
    assert!(delta.edit.terrain.is_none());
    assert!(delta.edit.vegetation.is_none());
    let mut received = Snapshot::initial(before);
    delta.apply(&mut received).unwrap();
    assert_eq!(received.scene.entities, after.scene.entities);
    assert_eq!(received.scene.vegetation, after.scene.vegetation);
    assert_eq!(received.scene.environment, after.scene.environment);
    assert_eq!(received.metrics.tick, 60);
    assert_eq!(received.scene, after.scene);
}

#[test]
fn moving_a_non_physical_object_while_paused_updates_its_render_pose() {
    use tdark_core::simulation::{InputFrame, SceneEdit, Simulation};
    let mut scene = empty();
    scene.entities.push(floor(100, 0.));
    let mut simulation = Simulation::new(scene.clone());
    simulation.advance(
        0.,
        &InputFrame {
            paused: true,
            ..Default::default()
        },
    );
    let mut edited = scene.clone();
    edited.entities[0].transform.position = Vec3::new(3., 0., 0.);
    simulation
        .apply_edit(SceneEdit::between(1, &scene, &edited))
        .unwrap();
    let snapshot = simulation.snapshot();
    assert_eq!(
        snapshot
            .world_matrix(100, 0.)
            .transform_point3(Vec3::ZERO)
            .x,
        3.
    );
}
