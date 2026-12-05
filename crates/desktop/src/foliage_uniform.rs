//! Update wind buffers without invalidating thousands of material instances each frame.
use crate::foliage::WindMaterial;
use bevy::{
    ecs::system::{SystemParamItem, lifetimeless::SRes},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::*,
        renderer::{RenderDevice, RenderQueue},
    },
    solari::scene::wind::WindMeshes,
};
use std::{collections::HashMap, sync::Mutex};

#[derive(Resource, Default)]
pub struct WindBuffers(Mutex<HashMap<u32, Buffer>>);

impl AsBindGroup for WindMaterial {
    type Data = ();
    type Param = SRes<WindBuffers>;

    fn label() -> &'static str {
        "shared foliage wind"
    }

    fn bind_group_data(&self) -> Self::Data {}

    fn build_bind_group(
        &self,
        _: &BindGroupLayout,
        device: &RenderDevice,
        buffers: &mut SystemParamItem<'_, '_, Self::Param>,
        _: bool,
        output: &mut BindGroupBuilder,
    ) -> Result<(), AsBindGroupError> {
        let mut buffers = buffers.0.lock().expect("wind buffers poisoned");
        let buffer = buffers
            .entry(self.flexibility.to_bits())
            .or_insert_with(|| {
                device.create_buffer(&BufferDescriptor {
                    label: Some(Self::label()),
                    size: 80,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            });
        output
            .binding_resources
            .0
            .push((100, UnpreparedBindingResource::Buffer(buffer.clone())));
        Ok(())
    }

    fn bind_group_layout_entries(_: &RenderDevice, _: bool) -> Vec<BindGroupLayoutEntry> {
        vec![BindGroupLayoutEntry {
            binding: 100,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: BufferSize::new(80),
            },
            count: None,
        }]
    }
}

pub fn install(app: &mut App) {
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .init_resource::<WindBuffers>()
            .add_systems(Render, upload.in_set(RenderSystems::PrepareResources));
    }
}

fn upload(
    wind: Res<WindMeshes>,
    buffers: Res<WindBuffers>,
    queue: Res<RenderQueue>,
    mut previous: Local<Option<([f32; 4], [f32; 4])>>,
) {
    if !wind.render_enabled {
        return;
    }
    let old = previous.unwrap_or((wind.velocity_time, wind.gust));
    for (flexibility, buffer) in buffers.0.lock().expect("wind buffers poisoned").iter() {
        let values = [
            wind.velocity_time,
            wind.gust,
            old.0,
            old.1,
            [f32::from_bits(*flexibility), 0., 0., 0.],
        ];
        let bytes: Vec<u8> = values
            .into_iter()
            .flatten()
            .flat_map(f32::to_ne_bytes)
            .collect();
        queue.write_buffer(buffer, 0, &bytes);
    }
    *previous = Some((wind.velocity_time, wind.gust));
}
