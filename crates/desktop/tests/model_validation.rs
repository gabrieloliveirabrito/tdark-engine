use std::path::{Path, PathBuf};
use tdark_desktop::importer::validate_geometry;

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0.join("triangle.gltf"));
        let _ = std::fs::remove_file(self.0.join("triangle.bin"));
        let _ = std::fs::remove_dir(&self.0);
    }
}

#[test]
fn invalid_buffers_are_diagnosed_and_a_corrected_model_clears_the_error() {
    let fixture = Fixture(std::env::temp_dir().join(format!(
        "tdark-model-validation-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    )));
    std::fs::create_dir(&fixture.0).unwrap();
    let document = serde_json::json!({
        "asset": {"version":"2.0"},
        "buffers": [{"uri":"triangle.bin","byteLength":42}],
        "bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":6}],
        "accessors":[
            {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
            {"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],
        "nodes":[{"mesh":0}],"scenes":[{"nodes":[0]}],"scene":0
    });
    let model = fixture.0.join("triangle.gltf");
    std::fs::write(&model, document.to_string()).unwrap();
    let mut bytes = [0., 0., 0., 1., 0., 0., 0., 1., 0.]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect::<Vec<_>>();
    bytes.extend([0_u16, 1, 2].into_iter().flat_map(u16::to_le_bytes));
    let buffer = fixture.0.join("triangle.bin");
    std::fs::write(&buffer, &bytes).unwrap();
    validate_geometry(&model).unwrap();
    bytes[40..42].copy_from_slice(&3_u16.to_le_bytes());
    std::fs::write(&buffer, &bytes).unwrap();
    assert!(
        validate_geometry(&model)
            .unwrap_err()
            .contains("vértices inexistentes")
    );
    bytes[40..42].copy_from_slice(&2_u16.to_le_bytes());
    bytes[..4].copy_from_slice(&f32::NAN.to_le_bytes());
    std::fs::write(&buffer, &bytes).unwrap();
    assert!(
        validate_geometry(&model)
            .unwrap_err()
            .contains("não finitas")
    );
    bytes[..4].copy_from_slice(&0_f32.to_le_bytes());
    std::fs::write(buffer, bytes).unwrap();
    validate_geometry(&model).unwrap();
    let mut document = document;
    document["buffers"][0]["uri"] = serde_json::json!("%2e%2e/outside.bin");
    std::fs::write(&model, document.to_string()).unwrap();
    assert!(
        validate_geometry(&model)
            .unwrap_err()
            .contains("fora da pasta")
    );
}

#[test]
fn the_tactical_soldier_has_no_confirmed_geometry_defect() {
    let model = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../examples/tdark-sandbox/Assets/Models/Characters/TacticalSoldier/TacticalSoldier.glb",
    );
    validate_geometry(&model).unwrap();
}
