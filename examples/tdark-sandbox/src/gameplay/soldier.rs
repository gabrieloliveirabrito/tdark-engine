//! Armed enemy rules belong to the game; the engine supplies navigation and rays.
use std::collections::BTreeMap;
use tdark_core::{
    SceneType,
    components::GameClass,
    math::{EulerRot, Mat4, Quat, Vec3},
    physics::{Physics, QueryOptions},
    scene::{ClassDefinition, EntityId, Living, NavigationAgent, Scene, SceneEntity, Transform},
};

#[derive(SceneType)]
pub struct Soldier {
    #[base]
    pub living: Living,
    #[component]
    pub navigation: NavigationAgent,
    #[inspect]
    pub detection_range: f32,
    #[inspect]
    pub attack_range: f32,
    #[inspect]
    pub damage: f32,
    #[inspect]
    pub fire_interval: f32,
    #[inspect]
    pub respawn_remaining: f32,
}

impl GameClass for Soldier {
    fn read(entity: &SceneEntity) -> Option<Self> {
        let class = entity.class.as_ref()?;
        if class.rust_type != std::any::type_name::<Self>() {
            return None;
        }
        let number = |key: &str, default: f32| {
            class
                .properties
                .get(key)
                .and_then(|value| value.as_f64())
                .map(|value| value as f32)
                .filter(|value| value.is_finite())
                .unwrap_or(default)
                .max(0.)
        };
        Some(Self {
            living: entity.living.clone()?,
            navigation: entity.navigation.clone()?,
            detection_range: number("detection_range", 65.),
            attack_range: number("attack_range", 22.),
            damage: number("damage", 10.),
            fire_interval: number("fire_interval", 0.65).max(0.45),
            respawn_remaining: number("respawn_remaining", 0.),
        })
    }

    fn write(self, entity: &mut SceneEntity) {
        entity.living = Some(self.living);
        entity.navigation = Some(self.navigation);
        if let Some(class) = &mut entity.class {
            for (key, value) in [
                ("detection_range", self.detection_range),
                ("attack_range", self.attack_range),
                ("damage", self.damage),
                ("fire_interval", self.fire_interval),
                ("respawn_remaining", self.respawn_remaining),
            ] {
                class.properties.insert(key.into(), value.into());
            }
        }
    }
}

struct EnemyState {
    spawn: Transform,
    cooldown: f32,
    action_remaining: f32,
    reload_remaining: f32,
    flash_remaining: f32,
    memory_remaining: f32,
    last_seen: Vec3,
    rounds: u32,
}

#[derive(Default)]
pub struct Soldiers {
    enemies: BTreeMap<EntityId, EnemyState>,
}

impl Soldiers {
    pub fn tick(&mut self, scene: &mut Scene, physics: &Physics, dt: f32) {
        self.enemies.retain(|id, _| {
            scene
                .entity(*id)
                .is_some_and(|e| Soldier::read(e).is_some())
        });
        let player = scene
            .entities
            .iter()
            .find(|e| e.player_input.is_some() && e.enabled)
            .map(|e| {
                (
                    e.id,
                    scene.world_position(e.id),
                    e.living.as_ref().is_some_and(|l| l.health > 0.),
                )
            });
        let soldiers = scene
            .entities
            .iter()
            .filter_map(|e| Soldier::read(e).map(|soldier| (e.id, soldier)))
            .collect::<Vec<_>>();
        for (id, mut soldier) in soldiers {
            let state = self.enemies.entry(id).or_insert_with(|| EnemyState {
                spawn: scene.entity(id).unwrap().transform.clone(),
                cooldown: 0.9,
                action_remaining: 0.,
                reload_remaining: 0.,
                flash_remaining: 0.,
                memory_remaining: 0.,
                last_seen: scene.world_position(id),
                rounds: 6,
            });
            state.cooldown = (state.cooldown - dt).max(0.);
            state.action_remaining = (state.action_remaining - dt).max(0.);
            state.flash_remaining = (state.flash_remaining - dt).max(0.);
            state.memory_remaining = (state.memory_remaining - dt).max(0.);
            if soldier.living.health <= 0. {
                if soldier.respawn_remaining <= 0. {
                    soldier.respawn_remaining = 4.;
                    scene
                        .entities
                        .iter_mut()
                        .find(|e| e.id == id)
                        .unwrap()
                        .enabled = false;
                } else {
                    soldier.respawn_remaining = (soldier.respawn_remaining - dt).max(0.);
                    if soldier.respawn_remaining == 0. {
                        let entity = scene.entities.iter_mut().find(|e| e.id == id).unwrap();
                        entity.enabled = true;
                        entity.transform = state.spawn.clone();
                        entity.velocity = Vec3::ZERO;
                        soldier.living.health = 100.;
                        state.rounds = 6;
                        state.cooldown = 0.9;
                        state.action_remaining = 0.;
                        state.reload_remaining = 0.;
                        state.flash_remaining = 0.;
                        state.memory_remaining = 0.;
                    }
                }
                soldier.navigation.target = None;
                soldier.navigation.speed = 0.;
                soldier.navigation.patrol.clear();
                soldier.write(scene.entities.iter_mut().find(|e| e.id == id).unwrap());
                continue;
            }
            if !scene.enabled_in_hierarchy(id) {
                continue;
            }
            let origin = scene.world_position(id) + Vec3::Y * 0.55;
            let visible = player.is_some_and(|(player, position, alive)| {
                let delta = position + Vec3::Y * 0.25 - origin;
                alive
                    && delta.length() <= soldier.detection_range
                    && physics
                        .raycast(
                            origin,
                            delta,
                            delta.length() + 0.1,
                            QueryOptions {
                                ignore: Some(id),
                                ..Default::default()
                            },
                        )
                        .is_some_and(|hit| hit.entity == player)
            });
            if visible {
                state.last_seen = player.unwrap().1;
                state.memory_remaining = 5.;
            } else {
                // Reacquisition gives the player time to react after leaving cover.
                state.cooldown = state.cooldown.max(0.75);
            }
            let distance = (state.last_seen - scene.world_position(id))
                .with_y(0.)
                .length();
            let attacking = visible && distance <= soldier.attack_range;
            let begin_reload =
                state.rounds == 0 && state.action_remaining == 0. && state.reload_remaining == 0.;
            if begin_reload {
                state.reload_remaining = animation_info(scene, id, 4).1;
            }
            let reloading = state.reload_remaining > 0.;
            let moving = state.memory_remaining > 0.
                && !attacking
                && !reloading
                && state.action_remaining == 0.;
            soldier.navigation.target = None;
            soldier.navigation.patrol = if moving {
                vec![state.last_seen]
            } else {
                vec![]
            };
            soldier.navigation.patrol_index = 0;
            soldier.navigation.speed = if moving { soldier.living.speed } else { 0. };

            let mut clip = if moving { 2 } else { 1 };
            let mut restart = begin_reload;
            if reloading {
                clip = 4;
                state.reload_remaining = (state.reload_remaining - dt).max(0.);
                if state.reload_remaining == 0. {
                    state.rounds = 6;
                    state.cooldown = 0.65;
                    clip = 1;
                }
            } else if state.action_remaining > 0. {
                clip = 3;
            } else if attacking && state.cooldown == 0. {
                let (player_id, position, _) = player.unwrap();
                let facing = scene.entity(id).unwrap().transform.rotation_quat();
                let muzzle = scene.world_position(id) + facing * Vec3::new(-0.18, 0.3, 0.95);
                let direction = (position + Vec3::Y * 0.25 - muzzle).normalize_or_zero();
                // A fresh physics ray also blocks bullets when cover intersects the shot.
                let hit = physics.raycast(
                    muzzle,
                    direction,
                    soldier.attack_range + 2.,
                    QueryOptions {
                        ignore: Some(id),
                        ..Default::default()
                    },
                );
                let distance = hit
                    .as_ref()
                    .map_or(soldier.attack_range, |hit| hit.distance);
                if hit.as_ref().is_some_and(|hit| hit.entity == player_id) {
                    scene.invoke::<Living, _>(player_id, |living| {
                        living.health = (living.health - soldier.damage).max(0.);
                    });
                }
                tracer(scene, id, muzzle, direction, distance);
                state.flash_remaining = 0.07;
                state.cooldown = soldier.fire_interval;
                state.rounds -= 1;
                // The final shot finishes before the reload begins.
                state.action_remaining = animation_info(scene, id, 3).1;
                clip = 3;
                restart = true;
            }

            let facing = state.last_seen - scene.world_position(id);
            if state.memory_remaining > 0. && facing.with_y(0.).length_squared() > 0.001 {
                scene
                    .entities
                    .iter_mut()
                    .find(|e| e.id == id)
                    .unwrap()
                    .transform
                    .rotation
                    .y = facing.x.atan2(facing.z).to_degrees();
            }
            animate(scene, id, clip, restart);
            for entity in &mut scene.entities {
                if entity.parent == Some(id) && entity.name == "Soldier / tracer" {
                    entity.enabled = state.flash_remaining > 0.;
                }
                if entity.name == "Soldier / muzzle flash"
                    && entity.parent.is_some_and(|parent| parent == id)
                {
                    entity.enabled = state.flash_remaining > 0.;
                }
            }
            soldier.write(scene.entities.iter_mut().find(|e| e.id == id).unwrap());
        }
    }
}

fn animate(scene: &mut Scene, id: EntityId, clip: usize, restart: bool) {
    let (index, duration) = animation_info(scene, id, clip);
    for entity in &mut scene.entities {
        if entity.parent == Some(id)
            && let Some(animator) = &mut entity.animator
        {
            animator.clip = index;
            animator.duration_seconds = duration;
            animator.foot_markers = if clip == 2 {
                vec![duration * 0.25, duration * 0.75]
            } else {
                vec![]
            };
            animator.once = clip == 3 || clip == 4;
            animator.speed = 1.;
            if restart {
                animator.restart = animator.restart.wrapping_add(1);
            }
        }
    }
}

fn animation_info(scene: &Scene, id: EntityId, action: usize) -> (usize, f32) {
    let (name, duration) = match action {
        2 => ("Walk", 1.0666667),
        3 => ("Fire", 0.45),
        4 => ("Reload", 2.2),
        _ => ("Idle", 3.),
    };
    scene
        .entity(id)
        .and_then(|entity| entity.class.as_ref())
        .and_then(|class| class.properties.get("animations"))
        .and_then(|clips| clips.get(name))
        .and_then(|clip| {
            Some((
                clip.get("clip")?.as_u64()? as usize,
                clip.get("duration")?.as_f64()? as f32,
            ))
        })
        .filter(|(_, duration)| duration.is_finite() && *duration > 0.)
        .unwrap_or((action, duration))
}

fn tracer(scene: &mut Scene, id: EntityId, origin: Vec3, direction: Vec3, distance: f32) {
    let parent = scene.world_matrix(id).inverse();
    let world = Mat4::from_scale_rotation_translation(
        Vec3::new(0.018, 0.018, distance.max(0.01)),
        Quat::from_rotation_arc(Vec3::Z, direction),
        origin + direction * distance * 0.5,
    );
    let (scale, rotation, position) = (parent * world).to_scale_rotation_translation();
    let (yaw, pitch, roll) = rotation.to_euler(EulerRot::YXZ);
    if let Some(entity) = scene
        .entities
        .iter_mut()
        .find(|e| e.parent == Some(id) && e.name == "Soldier / tracer")
    {
        entity.transform = Transform {
            position,
            scale,
            rotation: Vec3::new(pitch, yaw, roll) * (180. / std::f32::consts::PI),
        };
        entity.enabled = true;
    }
}

pub fn definition() -> ClassDefinition {
    ClassDefinition {
        rust_type: std::any::type_name::<Soldier>().into(),
        base: Some("tdark_core::scene::Living".into()),
        source: "src/gameplay/soldier.rs".into(),
        description: "Soldado armado: visão bloqueada por obstáculos, perseguição pela navmesh, tiro, recarga, dano e reaparecimento.".into(),
    }
}
