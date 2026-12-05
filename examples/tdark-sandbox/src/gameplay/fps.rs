//! Project-owned shooting rules. The engine only supplies input and physics queries.
use tdark_core::{
    SceneType,
    components::GameClass,
    math::{Quat, Vec3},
    physics::{Physics, QueryOptions},
    scene::{ClassDefinition, Living, Scene, SceneEntity},
    simulation::InputFrame,
};

#[derive(SceneType)]
pub struct Rifle {
    #[inspect]
    pub ammo: u32,
    #[inspect]
    pub capacity: u32,
    #[inspect]
    pub reserve: u32,
    #[inspect]
    pub damage: f32,
}
impl Rifle {
    pub fn reload(&mut self) {
        let count = self.capacity.saturating_sub(self.ammo).min(self.reserve);
        self.ammo += count;
        self.reserve -= count;
    }
}
impl GameClass for Rifle {
    fn read(entity: &SceneEntity) -> Option<Self> {
        let class = entity.class.as_ref()?;
        if class.rust_type != std::any::type_name::<Self>() {
            return None;
        }
        let integer = |key: &str, default| {
            class
                .properties
                .get(key)
                .and_then(|v| v.as_u64())
                .unwrap_or(default) as u32
        };
        Some(Self {
            ammo: integer("ammo", 30),
            capacity: integer("capacity", 30),
            reserve: integer("reserve", 150),
            damage: class
                .properties
                .get("damage")
                .and_then(|v| v.as_f64())
                .unwrap_or(35.) as f32,
        })
    }
    fn write(self, entity: &mut SceneEntity) {
        if let Some(class) = &mut entity.class {
            for (key, value) in [
                ("ammo", self.ammo),
                ("capacity", self.capacity),
                ("reserve", self.reserve),
            ] {
                class.properties.insert(key.into(), value.into());
            }
            class.properties.insert("damage".into(), self.damage.into());
        }
    }
}
#[derive(SceneType)]
pub struct Target {
    #[base]
    pub living: Living,
    #[inspect]
    pub respawn_remaining: f32,
}
impl GameClass for Target {
    fn read(entity: &SceneEntity) -> Option<Self> {
        let class = entity.class.as_ref()?;
        if class.rust_type != std::any::type_name::<Self>() {
            return None;
        }
        Some(Self {
            living: entity.living.clone()?,
            respawn_remaining: class
                .properties
                .get("respawn_remaining")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.) as f32,
        })
    }
    fn write(self, entity: &mut SceneEntity) {
        entity.living = Some(self.living);
        if let Some(class) = &mut entity.class {
            class
                .properties
                .insert("respawn_remaining".into(), self.respawn_remaining.into());
        }
    }
}
#[derive(Default)]
pub struct FpsState {
    last_fire: u64,
    last_reload: u64,
    cooldown: f32,
    reload_remaining: f32,
    tracer_remaining: f32,
    recoil: f32,
    shots: u32,
    hits: u32,
    player_respawn: f32,
    player_spawn: Option<Vec3>,
    animation_remaining: f32,
    weapon_initialized: bool,
    reload_duration: f32,
}
impl FpsState {
    pub fn tick(&mut self, scene: &mut Scene, physics: &Physics, input: &InputFrame, dt: f32) {
        let Some(weapon) = scene
            .entities
            .iter()
            .find(|e| Rifle::read(e).is_some())
            .map(|e| e.id)
        else {
            return;
        };
        let Some((owner, _)) = scene.parent_component::<Living>(weapon) else {
            return;
        };
        if !self.weapon_initialized {
            self.weapon_initialized = true;
            self.animation_remaining = play_weapon_animation(scene, weapon, "Draw").unwrap_or(0.);
        }
        let was_animating = self.animation_remaining > 0.;
        self.animation_remaining = (self.animation_remaining - dt).max(0.);
        if was_animating && self.animation_remaining == 0. {
            play_weapon_animation(scene, weapon, "Idle");
        }
        let initial = *self
            .player_spawn
            .get_or_insert_with(|| scene.world_position(owner));
        let mut alive = scene
            .component::<Living>(owner)
            .is_some_and(|living| living.health > 0.);
        if !alive {
            if self.player_respawn == 0. {
                self.player_respawn = 3.;
            } else {
                self.player_respawn = (self.player_respawn - dt).max(0.);
                if self.player_respawn == 0. {
                    let half_height = scene.entity(owner).unwrap().collider_dimensions().y * 0.5;
                    let spawn = scene
                        .entities
                        .iter()
                        .find(|entity| entity.spawn_point && entity.enabled)
                        .map(|entity| {
                            scene.world_position(entity.id) + Vec3::Y * (half_height + 0.05)
                        })
                        .unwrap_or(initial);
                    if let Some(entity) =
                        scene.entities.iter_mut().find(|entity| entity.id == owner)
                    {
                        entity.transform.position = spawn;
                        entity.velocity = Vec3::ZERO;
                        entity.living.as_mut().unwrap().health = 100.;
                    }
                    alive = true;
                }
            }
        }
        let eye = input.aim_ray.as_ref().map_or_else(
            || scene.world_position(owner) + Vec3::Y * 0.65,
            |ray| ray.origin,
        );
        let direction = input.look_direction.normalize_or_zero();
        let shot_direction = input
            .aim_ray
            .as_ref()
            .map_or(direction, |ray| ray.direction.normalize_or_zero());
        self.cooldown = (self.cooldown - dt).max(0.);
        self.recoil *= (-dt * 18.).exp();
        self.tracer_remaining = (self.tracer_remaining - dt).max(0.);
        let was_reloading = self.reload_remaining > 0.;
        self.reload_remaining = (self.reload_remaining - dt).max(0.);
        if was_reloading && self.reload_remaining == 0. {
            scene.invoke_class::<Rifle, _>(weapon, |rifle, _| rifle.reload());
        }
        let reload = input.actions.get("Reload").copied().unwrap_or(0);
        if reload != self.last_reload {
            self.last_reload = reload;
            if alive
                && let Some(rifle) = Rifle::read(scene.entity(weapon).unwrap())
                && rifle.ammo < rifle.capacity
                && rifle.reserve > 0
                && self.reload_remaining == 0.
            {
                let clip = if rifle.ammo == 0 {
                    "Reload_Empty"
                } else {
                    "Reload"
                };
                self.reload_duration = play_weapon_animation(scene, weapon, clip).unwrap_or(1.6);
                self.reload_remaining = self.reload_duration;
                self.animation_remaining = self.reload_duration;
            }
        }
        let fire = input.actions.get("Fire").copied().unwrap_or(0);
        if fire != self.last_fire {
            self.last_fire = fire;
            if alive
                && self.cooldown == 0.
                && self.reload_remaining == 0.
                && direction.length_squared() > 0.5
            {
                let fired = scene
                    .invoke_class::<Rifle, _>(weapon, |rifle, _| {
                        if rifle.ammo == 0 {
                            return None;
                        }
                        rifle.ammo -= 1;
                        Some(rifle.damage)
                    })
                    .flatten();
                if let Some(damage) = fired {
                    let hit = physics.raycast(
                        eye,
                        shot_direction,
                        100.,
                        QueryOptions {
                            ignore: Some(owner),
                            ..Default::default()
                        },
                    );
                    let distance = hit.as_ref().map(|h| h.distance).unwrap_or(70.);
                    if let Some(hit) = hit {
                        let structural = scene
                            .component::<tdark_core::destruction::Destructible>(hit.entity)
                            .is_some()
                            || scene
                                .parent_component::<tdark_core::destruction::Destructible>(
                                    hit.entity,
                                )
                                .is_some();
                        let prop_damaged = scene.damage(
                            hit.entity,
                            tdark_core::destruction::DamageSource::Bullet(damage),
                        );
                        let victim = if structural {
                            None
                        } else if scene.component::<Living>(hit.entity).is_some() {
                            Some(hit.entity)
                        } else {
                            scene
                                .parent_component::<Living>(hit.entity)
                                .map(|(id, _)| id)
                        };
                        let damaged = victim
                            .and_then(|id| {
                                scene.invoke::<Living, _>(id, |living| {
                                    let alive = living.health > 0.;
                                    living.health = (living.health - damage).max(0.);
                                    alive
                                })
                            })
                            .unwrap_or(false);
                        if damaged || prop_damaged {
                            self.hits += 1;
                        }
                    }
                    self.shots += 1;
                    self.cooldown = 0.2;
                    self.recoil = 1.;
                    self.animation_remaining =
                        play_weapon_animation(scene, weapon, "Fire").unwrap_or(0.);
                    self.tracer_remaining = 0.07;
                    update_tracer(scene, eye, shot_direction, distance);
                }
            }
        }
        for entity in &mut scene.entities {
            if entity.name == "FPS / tracer" {
                entity.enabled = self.tracer_remaining > 0.;
            }
            if entity.name == "FPS / aim rig" {
                let yaw = (-direction.x).atan2(-direction.z);
                let pitch = direction.y.clamp(-1., 1.).asin() + self.recoil * 0.025;
                entity.transform.rotation = if entity.camera_anchor.is_some() {
                    Vec3::new((self.recoil * 0.025).to_degrees(), 0., 0.)
                } else {
                    Vec3::new(pitch.to_degrees(), yaw.to_degrees(), 0.)
                };
            }
            if entity.id == weapon {
                // Procedural movement remains available for the original static rifle.
                if entity.animator.is_none() {
                    entity.transform.position.z = -0.42 + self.recoil * 0.055;
                    let reload = (self.reload_remaining / self.reload_duration.max(0.01)
                        * std::f32::consts::PI)
                        .sin();
                    entity.transform.rotation.x = -reload * 35.;
                    entity.transform.position.y = -0.22 - reload * 0.12;
                }
            }
            if let Some(mut target) = Target::read(entity) {
                if target.living.health <= 0. && target.respawn_remaining == 0. {
                    entity.enabled = false;
                    target.respawn_remaining = 4.;
                } else if target.respawn_remaining > 0. {
                    target.respawn_remaining = (target.respawn_remaining - dt).max(0.);
                    if target.respawn_remaining == 0. {
                        target.living.health = 100.;
                        entity.enabled = true;
                    }
                }
                target.write(entity);
            }
        }

        let rifle = Rifle::read(scene.entity(weapon).unwrap()).unwrap();
        let health = scene
            .component::<Living>(owner)
            .map_or(0., |living| living.health);
        let status = if !alive {
            format!("RETORNO AO SPAWN EM {:.1}s", self.player_respawn)
        } else if self.reload_remaining > 0. {
            "RECARREGANDO".into()
        } else {
            "PRONTO".into()
        };
        for entity in &mut scene.entities {
            if entity.name == "FPS / HUD"
                && let Some(text) = &mut entity.ui_text
            {
                text.text = format!(
                    "TDARK / CAMPO TÁTICO\nVida {:.0}   |   {} / {}   reserva {}\nAcertos {} / {}  |  {}\nLMB disparar · R recarregar · Esc liberar mouse",
                    health,
                    rifle.ammo,
                    rifle.capacity,
                    rifle.reserve,
                    self.hits,
                    self.shots,
                    status
                );
            }
        }
    }
}
fn play_weapon_animation(scene: &mut Scene, weapon: u64, name: &str) -> Option<f32> {
    let entity = scene
        .entities
        .iter_mut()
        .find(|entity| entity.id == weapon)?;
    let clip = entity
        .class
        .as_ref()?
        .properties
        .get("animations")?
        .get(name)?;
    let index = clip.get("clip")?.as_u64()? as usize;
    let duration = clip.get("duration")?.as_f64()? as f32;
    let animator = entity.animator.as_mut()?;
    animator.clip = index;
    animator.duration_seconds = duration;
    animator.once = true;
    animator.speed = 1.;
    animator.restart = animator.restart.wrapping_add(1);
    Some(duration)
}
fn update_tracer(scene: &mut Scene, eye: Vec3, direction: Vec3, distance: f32) {
    if let Some(entity) = scene.entities.iter_mut().find(|e| e.name == "FPS / tracer") {
        let rotation = Quat::from_rotation_arc(Vec3::Z, direction);
        let (yaw, pitch, roll) = rotation.to_euler(tdark_core::math::EulerRot::YXZ);
        entity.transform.position = eye + direction * distance * 0.5;
        entity.transform.rotation = Vec3::new(pitch, yaw, roll) * (180. / std::f32::consts::PI);
        entity.transform.scale = Vec3::new(0.012, 0.012, distance.max(0.01));
        entity.enabled = true;
    }
}
pub fn definitions() -> Vec<ClassDefinition> {
    vec![
        ClassDefinition { rust_type: std::any::type_name::<Rifle>().into(), base: None,
            source: "src/gameplay/fps.rs".into(), description: "Rifle do projeto. Munição, recarga, disparo por raycast e acesso ao Living nos ancestrais.".into() },
        ClassDefinition { rust_type: std::any::type_name::<Target>().into(), base: Some("tdark_core::scene::Living".into()),
            source: "src/gameplay/fps.rs".into(), description: "Alvo de treino com vida e reaparecimento após quatro segundos.".into() },
    ]
}
