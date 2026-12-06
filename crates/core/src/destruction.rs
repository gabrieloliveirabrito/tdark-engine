//! Authoring data is inert. Only Simulation activates prepared fragment bodies.
use crate::{
    SceneType,
    scene::{BodyKind, EntityId, Scene, Transform},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
#[serde(default)]
pub struct Destructible {
    pub health: f32,
    pub bullet_multiplier: f32,
    pub impact_threshold_j: f32,
    pub impact_damage_per_j: f32,
    pub character_impacts: bool,
    pub pieces: u32,
    pub seed: u64,
    pub interior_color: [f32; 3],
    pub fragments: Vec<EntityId>,
    pub rest_transforms: Vec<Transform>,
    pub broken: bool,
}
impl Default for Destructible {
    fn default() -> Self {
        Self {
            health: 100.,
            bullet_multiplier: 1.,
            impact_threshold_j: 200.,
            impact_damage_per_j: 1.,
            character_impacts: false,
            pieces: 16,
            seed: 1,
            interior_color: [0.35, 0.32, 0.28],
            fragments: vec![],
            rest_transforms: vec![],
            broken: false,
        }
    }
}
impl Destructible {
    pub fn validate(&self) -> Result<(), String> {
        if [
            self.health,
            self.bullet_multiplier,
            self.impact_threshold_j,
            self.impact_damage_per_j,
        ]
        .into_iter()
        .chain(self.interior_color)
        .any(|value| !value.is_finite() || value < 0.)
            || !(2..=128).contains(&self.pieces)
            || self
                .interior_color
                .iter()
                .any(|value| !(0. ..=1.).contains(value))
            || self.fragments.len() > 128
            || (!self.rest_transforms.is_empty()
                && self.rest_transforms.len() != self.fragments.len())
            || self.rest_transforms.iter().any(|pose| {
                !pose.position.is_finite()
                    || !pose.rotation.is_finite()
                    || !pose.scale.is_finite()
                    || pose.scale.min_element() <= 0.
            })
        {
            return Err("Configuração de destruição inválida".into());
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug)]
pub enum DamageSource {
    Bullet(f32),
    Impact { energy_j: f32, character: bool },
    Script(f32),
}
impl Scene {
    /// Intact prefabs retain their original asset, including transparent materials.
    pub fn render_visible(&self, id: EntityId) -> bool {
        let Some(entity) = self.entity(id) else {
            return false;
        };
        self.enabled_in_hierarchy(id)
            && !entity
                .destructible
                .as_ref()
                .is_some_and(|config| config.broken && !config.fragments.is_empty())
            && !self.is_intact_fragment(id)
    }
    /// Invoke only after an explicit edit, never during loading or rendering.
    pub fn break_edited_prefabs(&mut self) {
        let edited =
            self.entities
                .iter()
                .filter_map(|root| {
                    let config = root.destructible.as_ref()?;
                    (!config.broken
                        && !config.rest_transforms.is_empty()
                        && config.fragments.iter().zip(&config.rest_transforms).any(
                            |(id, rest)| {
                                self.entity(*id)
                                    .is_some_and(|piece| piece.transform != *rest)
                            },
                        ))
                    .then_some(root.id)
                })
                .collect::<Vec<_>>();
        for root in edited {
            let _ = self.break_prefab(root);
        }
    }
    /// Finds a destructible on the hit entity or its ancestors; never breaks it here.
    pub fn damage(&mut self, hit: EntityId, source: DamageSource) -> bool {
        let mut current = Some(hit);
        let mut target = None;
        for _ in 0..self.entities.len() {
            let Some(entity) = current.and_then(|id| self.entity(id)) else {
                break;
            };
            if entity.destructible.is_some() {
                target = Some(entity.id);
                break;
            }
            current = entity.parent;
        }
        let Some(target) = target else { return false };
        let config = self
            .entities
            .iter_mut()
            .find(|entity| entity.id == target)
            .and_then(|entity| entity.destructible.as_mut())
            .unwrap();
        if config.broken || config.health <= 0. {
            return false;
        }
        let amount = match source {
            DamageSource::Bullet(amount) => amount * config.bullet_multiplier,
            DamageSource::Impact {
                energy_j,
                character,
            } => {
                if character && !config.character_impacts {
                    return false;
                }
                (energy_j - config.impact_threshold_j).max(0.) * config.impact_damage_per_j
            }
            DamageSource::Script(amount) => amount,
        };
        if !amount.is_finite() || amount <= 0. {
            return false;
        }
        config.health = (config.health - amount).max(0.);
        true
    }

    /// Explicit programmer command. Automatic calls belong exclusively to Simulation.
    pub fn break_prefab(&mut self, root: EntityId) -> Result<Vec<EntityId>, String> {
        let entity = self.entity(root).ok_or("Raiz inexistente")?;
        let config = entity
            .destructible
            .as_ref()
            .ok_or("Objeto sem destruição configurada")?;
        if config.broken {
            return Ok(vec![]);
        }
        if config.fragments.is_empty() {
            return Err("Prepare o prefab com Fraturar mesh".into());
        }
        let ids = config.fragments.clone();
        let velocity = entity.velocity;
        let mass = entity
            .rigid_body
            .as_ref()
            .map(|body| body.mass_kg)
            .unwrap_or(1.);
        let total = ids
            .iter()
            .filter_map(|id| self.entity(*id))
            .map(|part| {
                part.rigid_body
                    .as_ref()
                    .map(|body| body.mass_kg)
                    .unwrap_or(1.)
            })
            .sum::<f32>();
        if !mass.is_finite() || mass <= 0. || !total.is_finite() || total <= 0. {
            return Err("Massa do prefab inválida".into());
        }
        for id in &ids {
            if self
                .entity(*id)
                .is_none_or(|fragment| fragment.parent != Some(root))
            {
                return Err("Fragmento ausente ou fora da raiz".into());
            }
        }
        for entity in &mut self.entities {
            if entity.id == root {
                entity.collider = None;
                entity.body = BodyKind::Fixed;
                let config = entity.destructible.as_mut().unwrap();
                config.health = 0.;
                config.broken = true;
            } else if ids.contains(&entity.id) {
                entity.body = BodyKind::Dynamic;
                entity.velocity = velocity;
                let body = entity.rigid_body.get_or_insert_default();
                body.mass_kg = mass * (body.mass_kg / total);
            }
        }
        Ok(ids)
    }
    pub fn is_intact_fragment(&self, id: EntityId) -> bool {
        self.entity(id)
            .and_then(|entity| entity.parent)
            .and_then(|parent| self.entity(parent))
            .and_then(|root| root.destructible.as_ref())
            .is_some_and(|config| !config.broken && config.fragments.contains(&id))
    }
}
