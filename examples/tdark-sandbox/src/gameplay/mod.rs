pub mod ally;
pub mod door;
pub mod fps;
pub mod monster;
pub mod soldier;
use tdark_core::scene::ClassDefinition;
pub fn definitions() -> Vec<ClassDefinition> {
    let mut classes = vec![
        monster::definition(),
        ally::definition(),
        door::definition(),
        soldier::definition(),
    ];
    classes.extend(fps::definitions());
    classes
}

#[cfg(test)]
mod tests {
    #[test]
    fn real_humanoid_asset_has_a_rig_and_a_walk_clip() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("Assets/kenney/walk-adventurer.glb");
        let model = tdark_desktop::importer::inspect(&path).unwrap();
        assert_eq!(model.ragdoll.setup.len(), 45);
        let walk = model.clips.iter().find(|clip| clip.name == "Walk").unwrap();
        assert!(walk.duration_seconds > 0.4 && walk.duration_seconds < 3.);
    }
}
