//! Model metadata API shared by the editor and independent project tools.
use std::path::Path;
use tdark_core::scene::Ragdoll;
fn safe_uri(uri: &str) -> bool {
    if uri.starts_with("data:") {
        return true;
    }
    let Ok(relative) = percent_encoding::percent_decode_str(uri).decode_utf8() else {
        return false;
    };
    !Path::new(relative.as_ref()).is_absolute()
        && !relative.contains(':')
        && !relative.split(['/', '\\']).any(|part| part == "..")
}
pub struct ImportedClip {
    pub name: String,
    pub duration_seconds: f32,
}
pub struct ImportedModel {
    pub clips: Vec<ImportedClip>,
    pub ragdoll: Ragdoll,
}

/// Verify source buffers off the render thread. Slowness alone is not a defect.
pub fn validate_geometry(path: &Path) -> Result<(), String> {
    let gltf = gltf::Gltf::open(path).map_err(|error| format!("glTF inválido: {error}"))?;
    for buffer in gltf.buffers() {
        if let gltf::buffer::Source::Uri(uri) = buffer.source()
            && !safe_uri(uri)
        {
            return Err("Buffer glTF fora da pasta do modelo".into());
        }
    }
    let buffers = gltf::import_buffers(&gltf.document, path.parent(), gltf.blob.clone())
        .map_err(|error| format!("Buffer do modelo inválido: {error}"))?;
    let mut primitives = 0;
    for node in gltf.nodes() {
        let Some(mesh) = node.mesh() else { continue };
        for primitive in mesh.primitives() {
            primitives += 1;
            let read =
                primitive.reader(|buffer| buffers.get(buffer.index()).map(|data| &data.0[..]));
            let positions = read
                .read_positions()
                .ok_or("Modelo sem posições de vértices")?;
            let count = positions.len();
            if primitive
                .attributes()
                .any(|(_, accessor)| accessor.count() != count)
            {
                return Err(format!(
                    "Malha #{} tem atributos com quantidades diferentes de vértices",
                    mesh.index()
                ));
            }
            if count == 0
                || positions
                    .into_iter()
                    .flatten()
                    .any(|value| !value.is_finite())
            {
                return Err(format!(
                    "Malha #{} contém posições vazias ou não finitas",
                    mesh.index()
                ));
            }
            if read
                .read_indices()
                .is_some_and(|indices| indices.into_u32().any(|index| index as usize >= count))
            {
                return Err(format!(
                    "Malha #{} referencia vértices inexistentes",
                    mesh.index()
                ));
            }
            if read
                .read_normals()
                .is_some_and(|normals| normals.flatten().any(|value| !value.is_finite()))
            {
                return Err(format!(
                    "Malha #{} contém normais não finitas",
                    mesh.index()
                ));
            }
            if let Some(skin) = node.skin() {
                let joints = skin.joints().len();
                if read.read_joints(0).is_some_and(|indices| {
                    indices
                        .into_u16()
                        .flatten()
                        .any(|index| usize::from(index) >= joints)
                }) {
                    return Err(format!(
                        "Malha #{} referencia ossos inexistentes",
                        mesh.index()
                    ));
                }
                if read.read_weights(0).is_some_and(|weights| {
                    weights.into_f32().any(|values| {
                        values
                            .iter()
                            .any(|weight| !weight.is_finite() || *weight < 0.)
                            || values.iter().sum::<f32>() <= f32::EPSILON
                    })
                }) {
                    return Err(format!(
                        "Malha #{} contém pesos de skinning inválidos",
                        mesh.index()
                    ));
                }
            }
        }
    }
    if primitives == 0 {
        return Err("Modelo sem geometria renderizável".into());
    }
    crate::animation::clip_durations(&gltf, path.parent().unwrap_or(Path::new(".")))?;
    Ok(())
}
pub fn inspect(path: &Path) -> Result<ImportedModel, String> {
    let gltf = gltf::Gltf::open(path).map_err(|e| e.to_string())?;
    for buffer in gltf.buffers() {
        if let gltf::buffer::Source::Uri(uri) = buffer.source()
            && !safe_uri(uri)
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
