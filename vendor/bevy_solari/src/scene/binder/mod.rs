mod allocator;
mod assets;
mod bind_group;
mod geometry;
mod instances;
mod lights;
mod tlas;
mod tlas_build;

use self::assets::{AssetState, MAX_TEXTURE_COUNT};
pub use self::bind_group::prepare_raytracing_scene_bind_group;
use self::bind_group::{BindGroupCacheState, GpuEnvironmentMapLight};
use self::instances::{
    ChangedInstanceFilter, InstanceInputs, InstanceQueryData, InstanceState, MAX_MESH_SLAB_COUNT,
};
use self::lights::LightState;
use self::tlas::TlasState;
pub use self::tlas::{TlasInstanceSetupPipeline, build_raytracing_tlas};
use super::{RaytracingMesh3d, blas::BlasManager, extract::StandardMaterialAssets};
use bevy_ecs::{
    entity::Entity,
    lifecycle::RemovedComponents,
    resource::Resource,
    system::{Query, Res, ResMut},
    world::{FromWorld, World},
};
use bevy_pbr::ExtractedDirectionalLight;
use bevy_render::{
    mesh::allocator::MeshAllocator,
    render_asset::{ExtractedAssets, RenderAssets},
    render_resource::{binding_types::*, *},
    renderer::{RenderDevice, RenderQueue},
    texture::GpuImage,
};
use tracing::info_span;

/// Insert this resource into the render world to make the raytracing scene retain the previous
/// frame's TLAS and the light id translation table that maps into it.
///
/// This is useful for temporal techniques that need last frame's data. Retaining it costs a second
/// TLAS allocation and rebuild, so the scene only does so while something asks for it.
#[derive(Resource, Default)]
pub struct RaytracingSceneNeedsPreviousFrameData;

#[derive(Resource)]
pub struct RaytracingSceneBindings {
    pub packed_geometry: bool,
    pub geometry_error: Option<String>,
    vertex_arena: geometry::GeometryArena,
    index_arena: geometry::GeometryArena,
    pub bind_group: Option<BindGroup>,
    pub bind_group_layout: BindGroupLayoutDescriptor,
    assets: AssetState,
    instances: InstanceState,
    lights: LightState,
    tlas: TlasState,
    bind_groups: BindGroupCacheState,
    environment_map_light_sampler: Sampler,
    environment_map_light_buffer: StorageBuffer<GpuEnvironmentMapLight>,
}

impl RaytracingSceneBindings {
    /// Records that a lighting pass read `previous_frame_light_id_translations`, so the next
    /// frame's table translates from this frame's light ids rather than older ones.
    pub fn note_light_translations_consumed(&self) {
        self.lights.note_translations_consumed();
    }
}

impl FromWorld for RaytracingSceneBindings {
    fn from_world(world: &mut World) -> Self {
        let render_device = world.resource::<RenderDevice>();
        let packed_geometry = !render_device
            .features()
            .contains(WgpuFeatures::BUFFER_BINDING_ARRAY);
        // DX12 adapters commonly expose 2048 sampler-array elements, even when
        // sampled-image arrays allow more. Reserve two samplers for the sky.
        let limits = render_device.limits();
        let texture_capacity = std::num::NonZeroU32::new(
            MAX_TEXTURE_COUNT.get()
                .min(limits.max_binding_array_elements_per_shader_stage.saturating_sub(2))
                .min(limits.max_binding_array_sampler_elements_per_shader_stage.saturating_sub(2))
                .max(1),
        ).unwrap();
        let geometry_binding = || {
            let entry = storage_buffer_read_only_sized(false, None);
            if packed_geometry {
                entry
            } else {
                entry.count(MAX_MESH_SLAB_COUNT)
            }
        };

        let bind_group_layout = BindGroupLayoutDescriptor::new(
            "raytracing_scene_bind_group_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::COMPUTE,
                (
                    geometry_binding(),
                    geometry_binding(),
                    texture_2d(TextureSampleType::Float { filterable: true })
                        .count(texture_capacity),
                    sampler(SamplerBindingType::Filtering).count(texture_capacity),
                    storage_buffer_read_only_sized(false, None),
                    acceleration_structure(),
                    acceleration_structure(),
                    storage_buffer_read_only_sized(false, None),
                    storage_buffer_read_only_sized(false, None),
                    storage_buffer_read_only_sized(false, None),
                    storage_buffer_read_only_sized(false, None),
                    storage_buffer_read_only_sized(false, None),
                    storage_buffer_read_only_sized(false, None),
                    storage_buffer_read_only_sized(false, None),
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    texture_cube(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    storage_buffer_read_only_sized(false, None),
                ),
            ),
        );

        let environment_map_light_sampler = render_device.create_sampler(&SamplerDescriptor {
            label: Some("solari_environment_map_light_sampler"),
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            address_mode_w: AddressMode::ClampToEdge,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            ..Default::default()
        });

        let mut environment_map_light_buffer = StorageBuffer::<GpuEnvironmentMapLight>::default();
        environment_map_light_buffer.set_label(Some("solari_environment_map_light"));

        Self {
            packed_geometry,
            geometry_error: None,
            vertex_arena: geometry::GeometryArena::new(48, "solari_packed_vertices"),
            index_arena: geometry::GeometryArena::new(4, "solari_packed_indices"),
            bind_group: None,
            bind_group_layout,
            assets: AssetState::new(texture_capacity.get()),
            instances: InstanceState::new(),
            lights: LightState::new(),
            tlas: TlasState::new(render_device),
            bind_groups: BindGroupCacheState::new(render_device),
            environment_map_light_sampler,
            environment_map_light_buffer,
        }
    }
}

/// Applies this frame's scene changes to the retained buffers, binding arrays and TLAS.
pub fn prepare_raytracing_scene_resources(
    instances: Query<InstanceQueryData>,
    changed_instances: Query<Entity, ChangedInstanceFilter>,
    mut removed_instances: RemovedComponents<RaytracingMesh3d>,
    directional_lights: Query<(Entity, &ExtractedDirectionalLight)>,
    needs_previous_frame_data: Option<Res<RaytracingSceneNeedsPreviousFrameData>>,
    mesh_allocator: Res<MeshAllocator>,
    blas_manager: Res<BlasManager>,
    material_assets: Res<StandardMaterialAssets>,
    wind: Res<super::wind::WindMeshes>,
    texture_assets: Res<RenderAssets<GpuImage>>,
    extracted_images: Res<ExtractedAssets<GpuImage>>,
    render_device: Res<RenderDevice>,
    render_queue: Res<RenderQueue>,
    pipeline_cache: Res<PipelineCache>,
    instance_setup_pipeline: Res<TlasInstanceSetupPipeline>,
    mut bindings: ResMut<RaytracingSceneBindings>,
) {
    let bindings = &mut *bindings;
    let needs_previous_frame_data = needs_previous_frame_data.is_some();

    // Roll light ids over before any removal or compaction writes this frame's translations
    bindings.lights.begin_frame(needs_previous_frame_data);

    bindings.assets.material_fades.clone_from(&wind.material_fades);

    // Update material and texture assets
    bindings
        .assets
        .update_materials(&mut bindings.instances, &material_assets, &texture_assets);
    bindings.assets.update_textures(
        &mut bindings.instances,
        &extracted_images,
        &texture_assets,
        &material_assets,
    );

    // Apply structural instance changes, now that asset slots are current
    bindings
        .instances
        .remove_instances(&mut bindings.lights, removed_instances.read());
    let inputs = InstanceInputs {
        assets: &bindings.assets,
        blas_manager: &blas_manager,
        mesh_allocator: &mesh_allocator,
    };
    bindings.instances.refresh_instances(
        &inputs,
        &mut bindings.lights,
        &instances,
        &changed_instances,
    );

    // Update the light set, now that emissive instances are resolved
    bindings.lights.update(&directional_lights);

    if bindings.packed_geometry {
        let mut dirty = bevy_platform::collections::HashSet::default();
        for mesh in blas_manager.changed_meshes() {
            if let Some(slice) = mesh_allocator.mesh_vertex_slice(mesh) {
                dirty.insert(slice.buffer.id());
            }
            if let Some(slice) = mesh_allocator.mesh_index_slice(mesh) {
                dirty.insert(slice.buffer.id());
            }
        }
        let result = bindings
            .vertex_arena
            .update(
                &bindings.instances.vertex_buffers,
                &dirty,
                &render_device,
                &render_queue,
            )
            .and_then(|vertices| {
                bindings
                    .index_arena
                    .update(
                        &bindings.instances.index_buffers,
                        &dirty,
                        &render_device,
                        &render_queue,
                    )
                    .map(|indices| vertices || indices)
            });
        match result {
            Ok(replaced) => {
                bindings.bind_groups.invalid |= replaced;
                bindings.geometry_error = None;
            }
            Err(error) => {
                if bindings.geometry_error.as_ref() != Some(&error) {
                    tracing::error!("{error}");
                }
                bindings.geometry_error = Some(error);
            }
        }
    }

    // Upload the above writes
    write_sparse_buffers(bindings, &render_device, &render_queue);

    // Prepare the next TLAS
    let build_ready = !bindings.tlas.uses_raw_build()
        || instance_setup_pipeline
            .id
            .and_then(|id| pipeline_cache.get_compute_pipeline(id))
            .is_some();
    bindings.tlas.advance(
        &bindings.instances,
        &mut bindings.bind_groups,
        &render_device,
        build_ready,
        needs_previous_frame_data,
    );
}

/// Grows every sparse buffer to hold at least one element, then snapshots its dirty set into
/// either a staged sparse update or a full reupload.
fn write_sparse_buffers(
    bindings: &mut RaytracingSceneBindings,
    device: &RenderDevice,
    queue: &RenderQueue,
) {
    let _span = info_span!("write_buffers").entered();

    let assets = &mut bindings.assets;
    assets.materials.grow(1);
    assets.materials.write_buffers(device, queue);

    let instances = &mut bindings.instances;
    instances.transforms.grow(1);
    instances.transforms.write_buffers(device, queue);
    instances.previous_frame_transforms.grow(1);
    instances
        .previous_frame_transforms
        .write_buffers(device, queue);
    instances.geometry_ids.grow(1);
    instances.geometry_ids.write_buffers(device, queue);
    instances.material_ids.grow(1);
    instances.material_ids.write_buffers(device, queue);
    if bindings.tlas.uses_raw_build() {
        instances.blas_refs.grow(1);
        instances.blas_refs.write_buffers(device, queue);
    }

    let lights = &mut bindings.lights;
    lights.sources.grow(1);
    lights.sources.write_buffers(device, queue);
    lights.directional_lights.grow(1);
    lights.directional_lights.write_buffers(device, queue);
    lights.previous_frame_id_translations.grow(1);
    lights
        .previous_frame_id_translations
        .write_buffers(device, queue);
}
