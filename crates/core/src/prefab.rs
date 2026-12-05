//! Portable object subtrees. Built-in entity references are remapped on insertion.
use crate::scene::{EntityId, Scene, SceneEntity, Terrain, next_id};
use glam::{EulerRot, Mat4, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prefab {
    pub version: u32,
    pub root: EntityId,
    pub entities: Vec<SceneEntity>,
}

impl Prefab {
    pub fn capture(scene: &Scene, root: EntityId) -> Result<Self, String> {
        scene.entity(root).ok_or("Objeto selecionado inexistente")?;
        let mut included = BTreeSet::from([root]);
        loop {
            let before = included.len();
            for entity in &scene.entities {
                if entity
                    .parent
                    .is_some_and(|parent| included.contains(&parent))
                {
                    included.insert(entity.id);
                }
            }
            if before == included.len() {
                break;
            }
        }
        let mut entities = scene
            .entities
            .iter()
            .filter(|entity| included.contains(&entity.id))
            .cloned()
            .collect::<Vec<_>>();
        let root_entity = entities
            .iter_mut()
            .find(|entity| entity.id == root)
            .unwrap();
        let matrix = scene.world_matrix(root);
        let (scale, rotation, _) = matrix.to_scale_rotation_translation();
        let rebuilt =
            Mat4::from_scale_rotation_translation(scale, rotation, matrix.w_axis.truncate());
        if matrix
            .to_cols_array()
            .iter()
            .zip(rebuilt.to_cols_array())
            .any(|(a, b)| (a - b).abs() > 0.001)
        {
            return Err(
                "A seleção tem cisalhamento herdado; salve o ancestral com a escala original"
                    .into(),
            );
        }
        let (yaw, pitch, roll) = rotation.to_euler(EulerRot::YXZ);
        root_entity.parent = None;
        root_entity.transform.position = Vec3::ZERO;
        root_entity.transform.rotation =
            Vec3::new(pitch.to_degrees(), yaw.to_degrees(), roll.to_degrees());
        root_entity.transform.scale = scale;
        let prefab = Self {
            version: 1,
            root,
            entities,
        };
        prefab.validate()?;
        Ok(prefab)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 || self.entities.is_empty() {
            return Err("Versão ou conteúdo de prefab inválido".into());
        }
        let scene = Scene {
            version: 1,
            name: "Prefab".into(),
            world_bounds: None,
            environment: Default::default(),
            terrain: Terrain {
                size: 1,
                heights: vec![0.; 4],
                revision: 0,
                holes: Default::default(),
                paint: Default::default(),
            },
            entities: self.entities.clone(),
            warnings: Vec::new(),
            vegetation: vec![],
        };
        scene.validate()?;
        let root = scene.entity(self.root).ok_or("Raiz do prefab ausente")?;
        if root.parent.is_some() {
            return Err("A raiz do prefab não pode ter pai externo".into());
        }
        let ids = self
            .entities
            .iter()
            .map(|entity| (entity.id, entity.id))
            .collect::<BTreeMap<_, _>>();
        for entity in &self.entities {
            let mut ancestor = entity;
            for _ in 0..self.entities.len() {
                if ancestor.id == self.root {
                    break;
                }
                ancestor = ancestor
                    .parent
                    .and_then(|id| scene.entity(id))
                    .ok_or("Prefab contém objetos desconectados da raiz")?;
            }
            if ancestor.id != self.root {
                return Err("Hierarquia de prefab inválida".into());
            }
            remap(&mut entity.clone(), &ids)?;
        }
        Ok(())
    }

    pub fn instantiate(
        &self,
        scene: &mut Scene,
        position: Vec3,
        source: &str,
    ) -> Result<EntityId, String> {
        self.validate()?;
        scene.validate()?;
        if !position.is_finite() {
            return Err("Posição de inserção inválida".into());
        }
        let ids = self
            .entities
            .iter()
            .map(|entity| (entity.id, next_id()))
            .collect::<BTreeMap<_, _>>();
        let root = ids[&self.root];
        let mut entities = self.entities.clone();
        for entity in &mut entities {
            remap(entity, &ids)?;
            if entity.id == root {
                entity.transform.position = position;
                entity.prefab = Some(source.into());
            }
        }
        scene.entities.extend(entities);
        Ok(root)
    }
}

fn remap(entity: &mut SceneEntity, ids: &BTreeMap<EntityId, EntityId>) -> Result<(), String> {
    let map = |id: EntityId| {
        ids.get(&id).copied().ok_or_else(|| {
            format!(
                "Referência externa #{id} em {}; inclua o objeto no prefab ou remova a referência",
                entity.name
            )
        })
    };
    let id = map(entity.id)?;
    if let Some(parent) = &mut entity.parent {
        *parent = map(*parent)?;
    }
    if let Some(joint) = &mut entity.joint {
        joint.connected = map(joint.connected)?;
    }
    if let Some(target) = entity
        .navigation
        .as_mut()
        .and_then(|navigation| navigation.target.as_mut())
    {
        *target = map(*target)?;
    }
    if let Some(source) = entity
        .footsteps
        .as_mut()
        .and_then(|footsteps| footsteps.animation_source.as_mut())
    {
        source.id = map(source.id)?;
    }
    if let Some(socket) = &mut entity.bone_socket {
        socket.rig = map(socket.rig)?;
    }
    if let Some(anchor) = &mut entity.camera_anchor {
        anchor.camera = map(anchor.camera)?;
    }
    if let Some(config) = &mut entity.destructible {
        for fragment in &mut config.fragments {
            *fragment = map(*fragment)?;
        }
    }
    entity.id = id;
    Ok(())
}
