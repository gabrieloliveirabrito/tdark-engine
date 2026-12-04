use tdark_core::{
    SceneType,
    physics::{Physics, QueryOptions},
    scene::{ClassDefinition, EntityId, EntityRef, Living, NavigationAgent, Scene, SceneEntity},
};

/// Game-owned enemy. NavigationAgent only executes the route this class chooses.
#[derive(SceneType)]
pub struct Monster {
    #[base]
    pub living: Living,
    #[inspect]
    pub target: Option<EntityRef<Living>>,
    #[component]
    pub navigation: NavigationAgent,
    #[inspect]
    pub detection_distance: f32,
    #[inspect]
    pub lose_distance: f32,
}
impl tdark_core::components::GameClass for Monster {
    fn read(entity: &SceneEntity) -> Option<Self> {
        if entity.class.as_ref()?.rust_type != std::any::type_name::<Self>() {
            return None;
        }
        Self::from_entity(entity)
    }
    fn write(self, entity: &mut SceneEntity) {
        entity.living = Some(self.living);
        entity.navigation = Some(self.navigation);
        if let Some(class) = &mut entity.class {
            class
                .properties
                .insert("detection_distance".into(), self.detection_distance.into());
            class
                .properties
                .insert("lose_distance".into(), self.lose_distance.into());
        }
    }
}
impl Monster {
    pub fn from_entity(entity: &SceneEntity) -> Option<Self> {
        let properties = &entity.class.as_ref()?.properties;
        Some(Self {
            living: entity.living.clone()?,
            target: entity.navigation.as_ref()?.target.map(EntityRef::new),
            navigation: entity.navigation.clone()?,
            detection_distance: properties
                .get("detection_distance")
                .and_then(|v| v.as_f64())
                .unwrap_or(8.) as f32,
            lose_distance: properties
                .get("lose_distance")
                .and_then(|v| v.as_f64())
                .unwrap_or(12.) as f32,
        })
    }
    pub fn think(&mut self, id: EntityId, player: EntityId, scene: &Scene, physics: &Physics) {
        let origin = scene.world_position(id);
        let delta = scene.world_position(player) - origin;
        let range = if self.target.is_some() {
            self.lose_distance
        } else {
            self.detection_distance
        };
        let visible = self.living.health > 0.
            && delta.length() <= range
            && physics
                .raycast(
                    origin,
                    delta,
                    delta.length(),
                    QueryOptions {
                        ignore: Some(id),
                        ..Default::default()
                    },
                )
                .is_some_and(|hit| hit.entity == player);
        self.target = visible.then(|| EntityRef::new(player));
        self.navigation.target = self.target.as_ref().map(|target| target.id);
    }
}
pub fn definition() -> ClassDefinition {
    ClassDefinition {
        rust_type: std::any::type_name::<Monster>().into(),
        base: Some("tdark_core::scene::Living".into()),
        source: "src/gameplay/monster.rs".into(),
        description: concat!(
            "Patrulha os pontos configurados. Persegue o jogador visível ",
            "dentro do alcance; usa distância de perda maior ",
            "para evitar alternância instável."
        )
        .into(),
    }
}
