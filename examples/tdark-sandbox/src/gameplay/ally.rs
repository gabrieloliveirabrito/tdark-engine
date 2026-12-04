use tdark_core::{
    SceneType,
    scene::{ClassDefinition, Living, NavigationAgent, SceneEntity},
};
#[derive(SceneType)]
pub struct Ally {
    #[base]
    pub living: Living,
    #[component]
    pub navigation: NavigationAgent,
}
impl Ally {
    pub fn from_entity(entity: &SceneEntity) -> Option<Self> {
        Some(Self {
            living: entity.living.clone()?,
            navigation: entity.navigation.clone()?,
        })
    }
}
pub fn definition() -> ClassDefinition {
    ClassDefinition {
        rust_type: std::any::type_name::<Ally>().into(),
        base: Some("tdark_core::scene::Living".into()),
        source: "src/gameplay/ally.rs".into(),
        description: concat!(
            "Segue o jogador pela navmesh e mantém distância de parada; ",
            "não decide perseguição por conta própria no core."
        )
        .into(),
    }
}
