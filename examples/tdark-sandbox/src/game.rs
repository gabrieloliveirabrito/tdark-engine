use crate::gameplay::{ally::Ally, monster::Monster};
use tdark_core::{game::GameCode, physics::Physics, scene::Scene};

#[derive(Default)]
pub struct SandboxGame {
    input: tdark_core::simulation::InputFrame,
    fps: crate::gameplay::fps::FpsState,
    soldiers: crate::gameplay::soldier::Soldiers,
}
impl GameCode for SandboxGame {
    fn receive_input(&mut self, input: &tdark_core::simulation::InputFrame) {
        self.input = input.clone();
    }
    fn before_physics(&mut self, scene: &mut Scene, physics: &Physics, dt: f32) {
        self.fps.tick(scene, physics, &self.input, dt);
        self.soldiers.tick(scene, physics, dt);
        let Some(player) = scene
            .entities
            .iter()
            .find(|e| e.enabled && e.player_input.is_some())
            .map(|e| e.id)
        else {
            return;
        };
        let mut navigation = Vec::new();
        for entity in &scene.entities {
            if !entity.enabled {
                continue;
            }
            match entity.class.as_ref().map(|c| c.rust_type.as_str()) {
                Some("tdark_sandbox::gameplay::monster::Monster") => {
                    if let Some(mut monster) = Monster::from_entity(entity) {
                        monster.think(entity.id, player, scene, physics);
                        navigation.push((entity.id, monster.navigation));
                    }
                }
                Some("tdark_sandbox::gameplay::ally::Ally") => {
                    if let Some(mut ally) = Ally::from_entity(entity) {
                        ally.navigation.target = (ally.living.health > 0.).then_some(player);
                        navigation.push((entity.id, ally.navigation));
                    }
                }
                _ => {}
            }
        }
        for (id, next) in navigation {
            if let Some(entity) = scene.entities.iter_mut().find(|e| e.id == id) {
                entity.navigation = Some(next);
            }
        }
    }
}
