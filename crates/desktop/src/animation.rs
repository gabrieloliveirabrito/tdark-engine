//! Read actual glTF clip times, rather than assuming a one-second loop.
use std::path::Path;

pub fn clip_durations(gltf: &gltf::Gltf, base: &Path) -> Result<Vec<f32>, String> {
    let buffers = gltf::import_buffers(&gltf.document, Some(base), gltf.blob.clone())
        .map_err(|e| format!("Buffers da animação: {e}"))?;
    durations(gltf, &buffers)
}
fn durations(gltf: &gltf::Gltf, buffers: &[gltf::buffer::Data]) -> Result<Vec<f32>, String> {
    gltf.animations()
        .map(|animation| {
            let mut duration = 0_f32;
            for channel in animation.channels() {
                let reader = channel.reader(|buffer| buffers.get(buffer.index()).map(|b| &b.0[..]));
                let times = reader.read_inputs().ok_or("Tempos de animação ausentes")?;
                let mut previous = -1_f32;
                for time in times {
                    if !time.is_finite() || time < 0. || time <= previous {
                        return Err("Tempos de animação inválidos".into());
                    }
                    previous = time;
                    duration = duration.max(time);
                }
            }
            if duration > 86400. {
                return Err(format!("Duração inválida no clip {}", animation.index()));
            }
            Ok(duration)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn scene_instantiation_has_registered_transform_and_visibility_types() {
        use bevy::prelude::*;
        let mut source = World::new();
        source.spawn((
            Transform::from_xyz(1., 2., 3.),
            Visibility::Visible,
            Name::new("Imported node"),
        ));
        let scene = bevy::world_serialization::WorldAsset::new(source);
        let mut destination = World::new();
        let app = App::new();
        let registry = app.world().resource::<AppTypeRegistry>();
        scene
            .write_to_world_with(
                &mut destination,
                &mut bevy::ecs::entity::EntityHashMap::default(),
                registry,
            )
            .unwrap();
        assert_eq!(
            destination
                .query::<&Transform>()
                .single(&destination)
                .unwrap()
                .translation,
            Vec3::new(1., 2., 3.)
        );
    }
    #[test]
    fn reads_clip_duration_from_samples_and_rejects_unsorted_times() {
        let json = serde_json::json!({
            "asset":{"version":"2.0"},"nodes":[{}],
            "buffers":[{"byteLength":32,"uri":"clip.bin"}],
            "bufferViews":[{"buffer":0,"byteLength":8},{"buffer":0,"byteOffset":8,"byteLength":24}],
            "accessors":[
                {"bufferView":0,"componentType":5126,"count":2,"type":"SCALAR","min":[0],"max":[2.75]},
                {"bufferView":1,"componentType":5126,"count":2,"type":"VEC3"}],
            "animations":[{"samplers":[{"input":0,"output":1}],"channels":[{"sampler":0,"target":{"node":0,"path":"translation"}}]}]
        });
        let gltf = gltf::Gltf::from_slice(json.to_string().as_bytes()).unwrap();
        let mut data = vec![0_u8; 32];
        data[4..8].copy_from_slice(&2.75_f32.to_le_bytes());
        assert_eq!(
            super::durations(&gltf, &[gltf::buffer::Data(data.clone())]).unwrap(),
            [2.75]
        );
        data[..4].copy_from_slice(&3_f32.to_le_bytes());
        assert!(super::durations(&gltf, &[gltf::buffer::Data(data)]).is_err());
    }
}
