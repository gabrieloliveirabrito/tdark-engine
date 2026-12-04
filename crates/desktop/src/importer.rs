//! Model metadata API shared by the editor and independent project tools.
use std::path::Path;
use tdark_core::scene::Ragdoll;
pub struct ImportedClip {
    pub name: String,
    pub duration_seconds: f32,
}
pub struct ImportedModel {
    pub clips: Vec<ImportedClip>,
    pub ragdoll: Ragdoll,
}
pub fn inspect(path: &Path) -> Result<ImportedModel, String> {
    let gltf = gltf::Gltf::open(path).map_err(|e| e.to_string())?;
    for buffer in gltf.buffers() {
        if let gltf::buffer::Source::Uri(uri) = buffer.source()
            && !uri.starts_with("data:")
            && (Path::new(uri).is_absolute()
                || uri.split(['/', '\\']).any(|p| p == "..")
                || uri.contains(':'))
        {
            return Err("Buffer glTF fora da pasta do modelo".into());
        }
    }
    let durations =
        crate::animation::clip_durations(&gltf, path.parent().unwrap_or(Path::new(".")))?;
    let clips = gltf
        .animations()
        .map(|clip| ImportedClip {
            name: clip.name().unwrap_or("Animation").into(),
            duration_seconds: durations[clip.index()],
        })
        .collect();
    Ok(ImportedModel {
        clips,
        ragdoll: crate::rig::suggest(&gltf),
    })
}
