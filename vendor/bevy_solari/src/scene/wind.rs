//! GPU deformation runs before BLAS builds, using the same wind function as raster.
use bevy_asset::{AssetId, embedded_asset, load_embedded_asset};
use bevy_ecs::{prelude::*, world::FromWorld};
use bevy_mesh::Mesh;
use bevy_platform::collections::{HashMap, HashSet};
use bevy_render::{
    diagnostic::{DiagnosticsRecorder, RecordDiagnostics},
    extract_resource::{ExtractResource, ExtractResourcePlugin},
    mesh::allocator::MeshAllocator,
    render_resource::{binding_types::*, *},
    renderer::{RenderDevice, RenderQueue},
};
use bytemuck::{Pod, Zeroable};
use std::sync::Arc;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct WindVertex {
    pub position_weight: [f32; 4],
    pub root_flex: [f32; 4],
}
#[derive(Resource, Clone, ExtractResource)]
#[extract_app(bevy_render::RenderApp)]
pub struct WindMeshes {
    pub render_enabled: bool,
    pub meshes: HashMap<AssetId<Mesh>, Arc<Vec<WindVertex>>>,
    pub velocity_time: [f32; 4],
    pub gust: [f32; 4],
    pub camera_position: [f32; 3],
    pub material_fades: HashMap<AssetId<bevy_pbr::StandardMaterial>, [f32; 2]>,
}
impl Default for WindMeshes {
    fn default() -> Self {
        Self { render_enabled: true, meshes: HashMap::default(), velocity_time: [0.; 4],
            gust: [0.; 4], camera_position: [0.; 3], material_fades: HashMap::default() }
    }
}
#[derive(Resource, Default)]
pub struct UpdatedWindMeshes(pub HashSet<AssetId<Mesh>>);
#[derive(Resource)]
pub(crate) struct WindPipeline {
    layout: BindGroupLayoutDescriptor,
    id: CachedComputePipelineId,
}
impl FromWorld for WindPipeline {
    fn from_world(world: &mut World) -> Self {
        let layout = BindGroupLayoutDescriptor::new(
            "foliage wind",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::COMPUTE,
                (
                    storage_buffer_read_only_sized(false, None),
                    storage_buffer_sized(false, None),
                    uniform_buffer_sized(false, None),
                ),
            ),
        );
        let shader = load_embedded_asset!(world, "wind.wesl");
        let id =
            world
                .resource::<PipelineCache>()
                .queue_compute_pipeline(ComputePipelineDescriptor {
                    label: Some("foliage wind".into()),
                    layout: vec![layout.clone()],
                    shader,
                    entry_point: Some("deform".into()),
                    ..Default::default()
                });
        Self { layout, id }
    }
}
#[derive(Default)]
pub struct WindCache {
    buffers: HashMap<AssetId<Mesh>, (Arc<Vec<WindVertex>>, Buffer)>,
    frame: Option<([f32; 4], [f32; 4])>,
}
pub fn install(app: &mut bevy_app::App) {
    embedded_asset!(app, "wind.wesl");
    app.init_resource::<WindMeshes>()
        .add_plugins(ExtractResourcePlugin::<WindMeshes>::default());
}
pub fn finish(render: &mut bevy_app::SubApp) {
    render
        .init_resource::<WindPipeline>()
        .init_resource::<UpdatedWindMeshes>();
}
pub(crate) fn deform(
    wind: Res<WindMeshes>,
    pipeline: Res<WindPipeline>,
    pipelines: Res<PipelineCache>,
    allocator: Res<MeshAllocator>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut updated: ResMut<UpdatedWindMeshes>,
    mut cache: Local<WindCache>,
    mut diagnostics: Option<ResMut<DiagnosticsRecorder>>,
) {
    updated.0.clear();
    cache.buffers.retain(|id, _| wind.meshes.contains_key(id));
    if !wind.render_enabled || wind.meshes.is_empty() { return; }
    let Some(gpu) = pipelines.get_compute_pipeline(pipeline.id) else {
        return;
    };
    let changed = cache.frame != Some((wind.velocity_time, wind.gust));
    cache.buffers.retain(|id, _| wind.meshes.contains_key(id));
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor {
        label: Some("foliage wind deformation"),
    });
    let span = diagnostics
        .as_mut()
        .map(|diagnostics| diagnostics.time_span(&mut encoder, "vegetation_wind"));
    for (id, vertices) in &wind.meshes {
        let fresh = cache
            .buffers
            .get(id)
            .is_none_or(|(old, _)| !Arc::ptr_eq(old, vertices));
        if !changed && !fresh {
            continue;
        }
        let Some(slice) = allocator.mesh_vertex_slice(id) else {
            continue;
        };
        if fresh {
            cache.buffers.insert(
                *id,
                (
                    vertices.clone(),
                    device.create_buffer_with_data(&BufferInitDescriptor {
                        label: Some("foliage wind source"),
                        contents: bytemuck::cast_slice(vertices),
                        usage: BufferUsages::STORAGE,
                    }),
                ),
            );
        }
        #[repr(C)]
        #[derive(Clone, Copy, Pod, Zeroable)]
        struct Uniform {
            velocity_time: [f32; 4],
            gust: [f32; 4],
            meta: [u32; 4],
        }
        let uniform = Uniform {
            velocity_time: wind.velocity_time,
            gust: wind.gust,
            meta: [vertices.len() as u32, slice.range.start, 0, 0],
        };
        let buffer = device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("wind frame"),
            contents: bytemuck::bytes_of(&uniform),
            usage: BufferUsages::UNIFORM,
        });
        let group = device.create_bind_group(
            "foliage wind",
            &pipelines.get_bind_group_layout(&pipeline.layout),
            &BindGroupEntries::sequential((
                cache.buffers[id].1.as_entire_binding(),
                slice.buffer.as_entire_binding(),
                buffer.as_entire_binding(),
            )),
        );
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("foliage wind"),
            ..Default::default()
        });
        pass.set_pipeline(gpu);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups((vertices.len() as u32).div_ceil(64), 1, 1);
        drop(pass);
        updated.0.insert(*id);
    }
    if let Some(span) = span {
        span.end(&mut encoder);
    }
    if !updated.0.is_empty() {
        queue.submit([encoder.finish()]);
    }
    cache.frame = Some((wind.velocity_time, wind.gust));
}
