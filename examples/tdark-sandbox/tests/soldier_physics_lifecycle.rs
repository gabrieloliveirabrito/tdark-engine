use std::collections::BTreeSet;
use tdark_core::{
    components::GameClass,
    io::load_scene,
    math::Vec3,
    physics::QueryOptions,
    scene::EntityId,
    simulation::{InputFrame, InputRay, Simulation},
};
use tdark_sandbox::{game::SandboxGame, gameplay::soldier::Soldier};

fn soldier_simulation(initially_dead: bool) -> (Simulation, EntityId, EntityId) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Assets/Scenes/fps.json");
    let mut scene = load_scene(&path).unwrap();
    let soldier = scene
        .entities
        .iter()
        .find(|entity| entity.name == "Armed Soldier / Living")
        .expect("The FPS fixture must contain the actual soldier")
        .id;
    let collider = soldier;
    // This fixture isolates physics resource reuse from combat movement.
    scene
        .entities
        .iter_mut()
        .find(|e| e.id == soldier)
        .unwrap()
        .living
        .as_mut()
        .unwrap()
        .speed = 0.;
    if initially_dead {
        let entity = scene.entities.iter_mut().find(|e| e.id == soldier).unwrap();
        entity.enabled = false;
        let mut enemy = Soldier::read(entity).unwrap();
        enemy.living.health = 0.;
        enemy.respawn_remaining = 0.05;
        enemy.write(entity);
    }
    let mut simulation = Simulation::new(scene);
    simulation.set_game(Box::new(SandboxGame::default()));
    (simulation, soldier, collider)
}

fn resource_handles(sim: &Simulation) -> (BTreeSet<(u32, u32)>, BTreeSet<(u32, u32)>) {
    (
        sim.physics
            .bodies
            .iter()
            .map(|(h, _)| h.into_raw_parts())
            .collect(),
        sim.physics
            .colliders
            .iter()
            .map(|(h, _)| h.into_raw_parts())
            .collect(),
    )
}

fn assert_activation(sim: &Simulation, collider: EntityId, enabled: bool) {
    let bodies = sim
        .physics
        .bodies
        .iter()
        .filter(|(_, body)| body.user_data == u128::from(collider))
        .collect::<Vec<_>>();
    let colliders = sim
        .physics
        .colliders
        .iter()
        .filter(|(_, shape)| shape.user_data == u128::from(collider))
        .collect::<Vec<_>>();
    assert_eq!(bodies.len(), 1, "Exactly one body must be retained");
    assert_eq!(colliders.len(), 1, "Exactly one collider must be retained");
    assert_eq!(bodies[0].1.is_enabled(), enabled);
    assert_eq!(colliders[0].1.is_enabled(), enabled);

    let center = sim.scene.world_position(collider);
    let options = QueryOptions::default();
    let contains = |ids: Vec<EntityId>| ids.contains(&collider);
    assert_eq!(
        contains(sim.physics.overlap(center, 0.1, 0., options)),
        enabled
    );
    let hits = sim
        .physics
        .raycast_all(center + Vec3::Z * 2., -Vec3::Z, 4., options);
    assert_eq!(hits.iter().any(|hit| hit.entity == collider), enabled);
    let hit = sim
        .physics
        .sweep(center + Vec3::Z * 2., -Vec3::Z, 4., 0.05, 0., options);
    assert_eq!(hit.is_some_and(|hit| hit.entity == collider), enabled);
}

#[test]
fn shots_disable_soldier_physics_and_respawns_reuse_all_handles() {
    let (mut sim, soldier, collider) = soldier_simulation(false);
    let resources = resource_handles(&sim);
    let navigation_revision = sim.nav.revision;
    let center = sim.scene.world_position(collider);
    let mut input = InputFrame {
        look_direction: -Vec3::Z,
        aim_ray: Some(InputRay {
            origin: center + Vec3::Z * 2.,
            direction: -Vec3::Z,
        }),
        ..Default::default()
    };
    let mut serial = 0;
    for _ in 0..3 {
        assert_activation(&sim, collider, true);
        for expected_health in [65., 30., 0.] {
            serial += 1;
            input.actions.insert("Fire".into(), serial);
            sim.tick(&input);
            assert_eq!(
                sim.scene
                    .entity(soldier)
                    .unwrap()
                    .living
                    .as_ref()
                    .unwrap()
                    .health,
                expected_health
            );
            if expected_health > 0. {
                for _ in 0..13 {
                    sim.tick(&input);
                }
            }
        }
        assert!(!sim.scene.entity(soldier).unwrap().enabled);
        assert_activation(&sim, collider, false);
        let mut respawned = false;
        for _ in 0..250 {
            sim.tick(&input);
            let enabled = sim.scene.entity(soldier).unwrap().enabled;
            assert_activation(&sim, collider, enabled);
            assert_eq!(
                resource_handles(&sim),
                resources,
                "Death and respawn must preserve every handle"
            );
            if enabled {
                assert_eq!(
                    sim.scene
                        .entity(soldier)
                        .unwrap()
                        .living
                        .as_ref()
                        .unwrap()
                        .health,
                    100.
                );
                respawned = true;
                break;
            }
        }
        assert!(respawned, "The soldier must respawn after its countdown");
        assert_eq!(sim.nav.revision, navigation_revision, "Death and respawn must not rebake static navigation");
    }
}

#[test]
fn initially_dead_soldier_starts_without_active_physics_and_reuses_handles_on_respawn() {
    let (mut sim, soldier, collider) = soldier_simulation(true);
    let resources = resource_handles(&sim);
    let navigation_revision = sim.nav.revision;
    assert_activation(&sim, collider, false);
    for _ in 0..5 {
        sim.tick(&InputFrame::default());
    }
    assert!(sim.scene.entity(soldier).unwrap().enabled);
    assert_activation(&sim, collider, true);
    assert_eq!(resource_handles(&sim), resources);
    assert_eq!(sim.nav.revision, navigation_revision);
}
