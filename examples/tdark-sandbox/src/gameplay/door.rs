use tdark_core::{
    SceneType,
    scene::{ClassDefinition, Joint, RigidBody},
};
/// The scene owns the geometry and hinge placement, measured in metres.
#[derive(SceneType)]
pub struct Door {
    #[component]
    pub hinge: Joint,
    #[component]
    pub rigid_body: RigidBody,
}
pub fn definition() -> ClassDefinition {
    ClassDefinition {
        rust_type: std::any::type_name::<Door>().into(),
        base: None,
        source: "src/gameplay/door.rs".into(),
        description: concat!(
            "Porta dinâmica com dobradiça. Folga de 8 cm sobre o chão, ",
            "massa de 30 kg e amortecimento angular. ",
            "Os corpos conectados não colidem entre si."
        )
        .into(),
    }
}
