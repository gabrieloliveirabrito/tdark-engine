//! Real renderer capabilities and reversible camera configuration.
use crate::{state::EditorState, view::SceneCamera};
use bevy::{
    camera::{CameraMainTextureUsages, Exposure},
    core_pipeline::tonemapping::Tonemapping,
    ecs::system::SystemParam,
    light::{DirectionalLightShadowMap, PointLightShadowMap},
    post_process::bloom::Bloom,
    prelude::*,
    render::{
        render_resource::TextureUsages,
        renderer::{RenderAdapterInfo, RenderDevice},
        view::Msaa,
    },
    solari::{
        SolariPlugins,
        pathtracer::Pathtracer,
        prelude::{RaytracingMesh3d, SolariLighting},
    },
};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tdark_core::graphics::{
    GraphicsSettings, RayTracing, RayTracingQuality, Reconstruction, ShadowQuality,
};

#[derive(Resource, Default, Clone, Serialize, Deserialize)]
pub struct GraphicsStatus {
    pub scene_camera_active: bool,
    pub simulation: Option<tdark_core::simulation::RuntimeMetrics>,
    pub vegetation: crate::foliage::VegetationStats,
    pub terrain_materials: crate::soil::SoilStats,
    pub frame_interval_ms: f64,
    pub recent_max_frame_interval_ms: f64,
    pub cpu_stage_ms: Vec<(String, f64)>,
    pub surface_acquire_ms: f64,
    pub surface_timeouts: u64,
    pub gpu: String,
    pub backend: String,
    pub fsr_available: bool,
    pub dlss_available: bool,
    pub dlss_frame_generation_available: bool,
    pub ray_tracing_available: bool,
    pub ray_tracing_missing_features: String,
    pub upscaling_requested: String,
    pub frame_generation_requested: String,
    pub ray_tracing_active: String,
    pub frames_rendered: u64,
    pub frames_generated: u64,
    pub fps_rendered: Option<f64>,
    pub fps_presented: Option<f64>,
    pub note: String,
    pub auto_exposure_active: bool,
    pub gpu_pass_ms: Vec<(String, f64)>,
    pub ray_reconstruction_available: bool,
    pub denoising_active: bool,
    pub reconstruction_active: String,
    pub temporal_history_resets: u64,
    pub ray_samples_per_frame: u32,
    pub path_samples_per_frame: u32,
    pub mesh_entities: usize,
    pub visible_mesh_entities: usize,
    pub raytracing_mesh_entities: usize,
    pub camera_position: [f32; 3],
    pub pipeline_health: PipelineHealth,
}
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct PipelineHealth {
    pub ready: usize,
    pub pending: usize,
    pub errors: Vec<String>,
}
#[derive(Resource, Default, Clone)]
pub struct SharedPipelineHealth(Arc<Mutex<PipelineHealth>>);
pub fn configure_diagnostics(app: &mut App) {
    let surfaces = bevy::render::view::window::SurfaceAcquisitionTimings::default();
    app.insert_resource(surfaces.clone());
    let shared = SharedPipelineHealth::default();
    app.insert_resource(shared.clone());
    if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
        render
            .insert_resource(surfaces)
            .insert_resource(shared)
            .add_systems(bevy::render::Render, collect_pipeline_health);
    }
}
fn collect_pipeline_health(
    cache: Res<bevy::render::render_resource::PipelineCache>,
    health: Res<SharedPipelineHealth>,
    scene: Option<Res<bevy::solari::scene::RaytracingSceneBindings>>,
) {
    use bevy::render::render_resource::CachedPipelineState;
    let mut report = PipelineHealth::default();
    if let Some(error) = scene
        .as_ref()
        .and_then(|scene| scene.geometry_error.as_ref())
    {
        report.errors.push(error.clone());
    }
    for pipeline in cache.pipelines() {
        match &pipeline.state {
            CachedPipelineState::Ok(_) => report.ready += 1,
            CachedPipelineState::Err(
                bevy::shader::ShaderCacheError::ShaderNotLoaded(_)
                | bevy::shader::ShaderCacheError::ShaderImportNotYetAvailable,
            ) => report.pending += 1,
            CachedPipelineState::Err(error) => {
                if report.errors.len() < 16 {
                    report
                        .errors
                        .push(error.to_string().chars().take(2048).collect());
                }
            }
            _ => report.pending += 1,
        }
    }
    if let Ok(mut latest) = health.0.lock() {
        *latest = report;
    }
}
#[derive(Resource, Default)]
pub struct AppliedGraphics(Option<GraphicsSettings>);
#[derive(Resource, Default)]
pub struct TemporalHistory {
    viewport: Option<UVec2>,
    settings: Option<GraphicsSettings>,
    pub resets: u64,
}
fn temporal_reset_required(
    previous_viewport: Option<UVec2>,
    previous_settings: Option<&GraphicsSettings>,
    viewport: UVec2,
    settings: &GraphicsSettings,
) -> bool {
    previous_viewport.is_some_and(|previous| viewport != previous)
        || previous_settings.is_some_and(|previous| previous != settings)
}
#[derive(Component)]
pub struct RasterShadows(bool);
#[derive(SystemParam)]
pub struct RenderResources<'w> {
    foliage: Res<'w, crate::foliage::FoliageCache>,
    soil: Res<'w, crate::soil::SoilCache>,
    timings: Res<'w, crate::diagnostics::CpuTimings>,
    surface_timings: Res<'w, bevy::render::view::window::SurfaceAcquisitionTimings>,
    device: Res<'w, RenderDevice>,
    adapter: Res<'w, RenderAdapterInfo>,
    pipeline_health: Res<'w, SharedPipelineHealth>,
    point_shadow_map: ResMut<'w, PointLightShadowMap>,
    diagnostics: Res<'w, bevy::diagnostic::DiagnosticsStore>,
    #[cfg(all(feature = "dlss-rr", any(target_os = "windows", target_os = "linux")))]
    rr_support: Option<Res<'w, bevy::anti_alias::dlss::DlssRayReconstructionSupported>>,
    #[cfg(all(feature = "dlss-rr", any(target_os = "windows", target_os = "linux")))]
    sr_support: Option<Res<'w, bevy::anti_alias::dlss::DlssSuperResolutionSupported>>,
}

/// Solari requires exactly position, normal, UV and tangent attributes, with U32
/// indices. Keep raster meshes intact (including vertex colors and skin data).
pub fn prepare_raytracing_meshes(
    mut commands: Commands,
    state: Res<EditorState>,
    device: Res<RenderDevice>,
    mut assets: ResMut<Assets<Mesh>>,
    mut events: MessageReader<AssetEvent<Mesh>>,
    mut copies: Local<std::collections::HashMap<AssetId<Mesh>, Handle<Mesh>>>,
    entities: Query<
        (
            Entity,
            &Mesh3d,
            Has<bevy::mesh::skinning::SkinnedMesh>,
            Option<&RaytracingMesh3d>,
        ),
        (
            Without<crate::selection::SelectionMesh>,
            Without<crate::foliage::Foliage>,
            Without<crate::reflections::ReflectionProxy>,
        ),
    >,
) {
    for event in events.read() {
        if let AssetEvent::Modified { id } | AssetEvent::Removed { id } = event {
            copies.remove(id);
        }
    }
    let enabled = state.settings.current.graphics.ray_tracing != RayTracing::Off
        && !(state.game_view && state.preview.is_some())
        && device
            .features()
            .contains(SolariPlugins::required_wgpu_features_for(device.features()));
    if !enabled {
        for (entity, _, _, ray) in &entities {
            if ray.is_some() {
                commands.entity(entity).remove::<RaytracingMesh3d>();
            }
        }
        copies.clear();
        return;
    }
    for (entity, source, skinned, ray) in &entities {
        // Static BLAS must never cast a frozen bind-pose shadow for an animated rig.
        if skinned {
            continue;
        }
        let handle = if let Some(handle) = copies.get(&source.id()) {
            handle.clone()
        } else {
            let Some(mesh) = assets.get(&source.0) else {
                continue;
            };
            let Some(mesh) = raytracing_mesh(mesh) else {
                continue;
            };
            let handle = assets.add(mesh);
            copies.insert(source.id(), handle.clone());
            handle
        };
        if ray.is_none_or(|ray| ray.0 != handle) {
            commands.entity(entity).insert(RaytracingMesh3d(handle));
        }
    }
}

pub(crate) fn raytracing_mesh(source: &Mesh) -> Option<Mesh> {
    use bevy::mesh::{Indices, PrimitiveTopology};
    if source.primitive_topology() != PrimitiveTopology::TriangleList {
        return None;
    }
    // Build only the ray payload: cloning Mesh also duplicates dense morph
    // buffers that are unnecessary after CPU deformation.
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    );
    for attribute in [
        Mesh::ATTRIBUTE_POSITION,
        Mesh::ATTRIBUTE_NORMAL,
        Mesh::ATTRIBUTE_UV_0,
        Mesh::ATTRIBUTE_TANGENT,
    ] {
        if let Some(values) = source.attribute(attribute.id) {
            mesh.insert_attribute(attribute, values.clone());
        }
    }
    let indices = match source.indices() {
        Some(Indices::U16(indices)) => indices.iter().map(|&i| u32::from(i)).collect(),
        Some(Indices::U32(indices)) => indices.clone(),
        None => (0..mesh.count_vertices() as u32).collect(),
    };
    mesh.insert_indices(Indices::U32(indices));
    if mesh.attribute(Mesh::ATTRIBUTE_UV_0).is_none() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; mesh.count_vertices()]);
    }
    if mesh.attribute(Mesh::ATTRIBUTE_NORMAL).is_none() {
        mesh.compute_normals();
    }
    if mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_none() && mesh.generate_tangents().is_err() {
        return None;
    }
    mesh.enable_raytracing = true;
    Some(mesh)
}

#[allow(clippy::too_many_arguments)]
pub fn apply(
    mut commands: Commands,
    state: Res<EditorState>,
    mut resources: RenderResources,
    mut applied: ResMut<AppliedGraphics>,
    mut status: ResMut<GraphicsStatus>,
    camera: Query<(Entity, &Camera, &GlobalTransform), With<SceneCamera>>,
    meshes: Query<(
        Entity,
        &Mesh3d,
        Option<&bevy::camera::visibility::ViewVisibility>,
        Option<&RaytracingMesh3d>,
    )>,
    mut lights: Query<
        (
            Entity,
            Option<&mut DirectionalLight>,
            Option<&mut PointLight>,
            Option<&RasterShadows>,
        ),
        Or<(With<DirectionalLight>, With<PointLight>)>,
    >,
    mut shadow_map: ResMut<DirectionalLightShadowMap>,
    mut window: Single<&mut Window, With<bevy::window::PrimaryWindow>>,
    mut counter_sample: Local<Option<(std::time::Instant, u64, u64)>>,
    mut report: Local<(bool, Option<std::path::PathBuf>, Option<std::time::Instant>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    #[cfg(any(target_os = "windows", target_os = "linux"))] support: Res<
        bevy_framegen::FrameGenSupport,
    >,
    #[cfg(any(target_os = "windows", target_os = "linux"))] stats: Res<
        bevy_framegen::FrameGenerationStats,
    >,
) {
    let _timer = resources.timings.measure("graphics");
    status.frame_interval_ms = f64::from(state.cpu_ms);
    status.simulation = state.live.as_ref().map(|snapshot| snapshot.metrics.clone());
    status.recent_max_frame_interval_ms =
        state.frame_times.iter().copied().fold(0., f32::max).into();
    status.cpu_stage_ms = resources.timings.snapshot();
    if let Ok(metrics) = resources.surface_timings.0.try_lock() {
        status.surface_acquire_ms = metrics.0;
        status.surface_timeouts = metrics.1;
    }
    let device = &resources.device;
    let adapter = &resources.adapter;
    let pipeline_health = &resources.pipeline_health;
    status.gpu = adapter.name.clone();
    status.gpu_pass_ms = resources
        .diagnostics
        .iter()
        .filter_map(|diagnostic| {
            let path = diagnostic.path().as_str();
            path.strip_suffix("/elapsed_gpu")
                .filter(|_| {
                    diagnostic
                        .measurement()
                        .is_some_and(|sample| sample.time.elapsed().as_secs_f32() < 1.)
                })
                .and_then(|pass| {
                    diagnostic
                        .smoothed()
                        .map(|milliseconds| (pass.to_owned(), milliseconds))
                })
        })
        .collect();
    status.gpu_pass_ms.sort_by(|a, b| a.0.cmp(&b.0));
    status.denoising_active = status
        .gpu_pass_ms
        .iter()
        .any(|(pass, _)| pass.contains("dlss_ray_reconstruction"));
    #[cfg(all(feature = "dlss-rr", any(target_os = "windows", target_os = "linux")))]
    {
        status.ray_reconstruction_available = resources.rr_support.is_some();
    }
    status.mesh_entities = meshes.iter().count();
    status.visible_mesh_entities = meshes
        .iter()
        .filter(|(_, _, visible, _)| visible.is_some_and(|v| v.get()))
        .count();
    status.raytracing_mesh_entities = meshes.iter().filter(|(_, _, _, ray)| ray.is_some()).count();
    if let Ok(health) = pipeline_health.0.lock() {
        status.pipeline_health = health.clone();
    }
    if let Ok((_, camera, transform)) = camera.single() {
        status.scene_camera_active = camera.is_active;
        status.camera_position = transform.translation().to_array();
    }
    if !report.0 {
        report.1 = std::env::args()
            .collect::<Vec<_>>()
            .windows(2)
            .find(|a| a[0] == "--render-report")
            .map(|a| std::path::PathBuf::from(&a[1]));
        report.0 = true;
    }
    if let Some(path) = &report.1
        && state.elapsed > 4.
        && report
            .2
            .is_none_or(|time| time.elapsed().as_secs_f32() >= 1.)
    {
        let _timer = resources.timings.measure("report_write");
        let _ = tdark_core::io::atomic_write(path, &*status);
        report.2 = Some(std::time::Instant::now());
    }
    status.backend = format!("{:?}", adapter.backend);
    status.vegetation = resources.foliage.stats.clone();
    status.terrain_materials = resources.soil.stats.clone();
    status.ray_tracing_available = device
        .features()
        .contains(SolariPlugins::required_wgpu_features_for(device.features()));
    status.ray_tracing_missing_features = if status.ray_tracing_available {
        String::new()
    } else {
        format!(
            "{:?}",
            SolariPlugins::required_wgpu_features_for(device.features())
                .difference(device.features())
        )
    };
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        status.fsr_available = support.fsr;
        status.dlss_available = support.dlss;
        #[cfg(feature = "dlss-rr")]
        {
            status.dlss_available |= resources.sr_support.is_some();
        }
        status.dlss_frame_generation_available = support.dlss_generated_frames > 0;
        status.frames_rendered = stats.rendered();
        status.frames_generated = stats.generated();
    }
    let config = &state.settings.current.graphics;
    let rt = status.ray_tracing_available && config.ray_tracing != RayTracing::Off;
    let reference = rt && config.ray_tracing == RayTracing::Reference;
    status.denoising_active &= config.ray_tracing == RayTracing::Realtime
        && matches!(
            config.reconstruction,
            Reconstruction::Auto | Reconstruction::Dlss
        );
    status.reconstruction_active = if !rt && config.reconstruction == Reconstruction::Off {
        "TAA nativo".into()
    } else if status.denoising_active {
        "DLSS Ray Reconstruction · passe GPU observado".into()
    } else if !reference
        && matches!(
            config.reconstruction,
            Reconstruction::Auto | Reconstruction::Dlss
        )
        && status
            .gpu_pass_ms
            .iter()
            .any(|(pass, _)| pass.contains("dlss_super_resolution"))
    {
        "DLSS Super Resolution · passe GPU observado".into()
    } else {
        "Nenhum passe DLSS medido neste momento".into()
    };
    if reference
        && matches!(
            config.reconstruction,
            Reconstruction::Auto | Reconstruction::Dlss
        )
    {
        status.reconstruction_active = "PT ativo; reconstrução temporal não aplicada".into();
    } else if rt
        && matches!(
            config.reconstruction,
            Reconstruction::Auto | Reconstruction::Dlss
        )
        && !status.denoising_active
        && !status
            .gpu_pass_ms
            .iter()
            .any(|(pass, _)| pass.contains("dlss_super_resolution"))
    {
        status.reconstruction_active = "ReSTIR ativo; DLSS Ray Reconstruction não observado".into();
    }
    status.ray_samples_per_frame = if rt && config.ray_tracing == RayTracing::Realtime {
        match config.ray_tracing_quality {
            RayTracingQuality::Performance => 1,
            RayTracingQuality::High => 4,
            RayTracingQuality::Ultra => 8,
        }
    } else {
        0
    };
    status.path_samples_per_frame = if rt && reference { 4 } else { 0 };
    window.title = format!(
        "TDark {} · {} | {} | {} | DLSS: {} | FSR: {} | RT: {}",
        if state.launcher {
            "Projetos"
        } else if state.standalone {
            "Runtime"
        } else {
            "Editor"
        },
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        status.backend,
        if status.dlss_available {
            "disponível"
        } else {
            "indisponível"
        },
        if status.fsr_available {
            "disponível"
        } else {
            "indisponível"
        },
        if status.ray_tracing_available {
            "disponível"
        } else {
            "indisponível"
        }
    );
    let total_presented = status.frames_rendered + status.frames_generated;
    if let Some((start, rendered, presented)) = *counter_sample {
        if start.elapsed().as_secs_f64() >= 0.5 {
            let elapsed = start.elapsed().as_secs_f64();
            status.fps_rendered = (status.frames_rendered > rendered)
                .then(|| (status.frames_rendered - rendered) as f64 / elapsed);
            status.fps_presented = (total_presented > presented)
                .then(|| (total_presented - presented) as f64 / elapsed);
            *counter_sample = Some((
                std::time::Instant::now(),
                status.frames_rendered,
                total_presented,
            ));
        }
    } else {
        *counter_sample = Some((
            std::time::Instant::now(),
            status.frames_rendered,
            total_presented,
        ));
    }
    // Raster shadow maps must not double the raytraced direct-light shadows.
    for (entity, directional, point, original) in &mut lights {
        let authored = original.map(|value| value.0).unwrap_or_else(|| {
            directional
                .as_ref()
                .is_some_and(|light| light.shadow_maps_enabled)
                || point
                    .as_ref()
                    .is_some_and(|light| light.shadow_maps_enabled)
        });
        if original.is_none() {
            commands.entity(entity).insert(RasterShadows(authored));
        }
        let enabled = authored && state.settings.current.shadows && !rt;
        if let Some(mut light) = directional {
            light.shadow_maps_enabled = enabled;
        }
        if let Some(mut light) = point {
            light.shadow_maps_enabled = enabled;
        }
    }
    // NGX rejects tiny transient targets while the dock layout initializes.
    if camera.iter().any(|(_, camera, _)| {
        camera
            .physical_viewport_size()
            .is_none_or(|size| size.x < 64 || size.y < 64)
    }) {
        return;
    }
    // The other API owns the visible Game image. Release unused large shadow
    // targets in this renderer while retaining the scene and its simulation.
    let suspend_scene =
        (state.preview.is_some() && state.game_view) || (state.render_worker && !state.game_view);
    shadow_map.size = (if suspend_scene {
        256
    } else {
        match config.shadow_quality {
            ShadowQuality::Medium => 2048,
            ShadowQuality::High => 4096,
            ShadowQuality::Ultra => 8192,
        }
    })
    .min(device.limits().max_texture_dimension_2d as usize);
    resources.point_shadow_map.size = if suspend_scene {
        128
    } else {
        match config.shadow_quality {
            ShadowQuality::Medium => 512,
            ShadowQuality::High => 1024,
            ShadowQuality::Ultra => 2048,
        }
    };
    if applied.0.as_ref() == Some(config) {
        return;
    }
    applied.0 = Some(config.clone());
    let deferred = rt || config.raster_reflections.ssr;
    let material_method = if deferred {
        bevy::material::OpaqueRendererMethod::Deferred
    } else {
        bevy::material::OpaqueRendererMethod::Forward
    };
    commands.insert_resource(if deferred {
        bevy::pbr::DefaultOpaqueRendererMethod::deferred()
    } else {
        bevy::pbr::DefaultOpaqueRendererMethod::forward()
    });
    for (_, material) in materials.iter_mut() {
        material.opaque_render_method = material_method;
    }
    status.note.clear();
    if config.ray_tracing != RayTracing::Off && !status.ray_tracing_available {
        status.note = format!(
            "Ray Tracing solicitado indisponível em {}. Use Vulkan nesta integração; reinicie ao trocar a API.",
            status.backend
        );
    }
    if !state.standalone && config.frame_generation != Reconstruction::Off {
        status.note = "A geração de quadros é aplicada na janela do executável do jogo.".into();
    }
    status.upscaling_requested = "Desligada".into();
    status.frame_generation_requested = "Desligada".into();
    status.ray_tracing_active = if rt {
        format!("{:?}", config.ray_tracing)
    } else {
        "Desligado".into()
    };
    for (entity, _, _) in &camera {
        let mut camera = commands.entity(entity);
        camera.remove::<bevy::anti_alias::taa::TemporalAntiAliasing>();
        if !rt && config.reconstruction == Reconstruction::Off {
            camera.insert(bevy::anti_alias::taa::TemporalAntiAliasing::default());
        }
        camera.insert((
            Msaa::Off,
            Exposure {
                ev100: config.exposure_ev100,
            },
            Tonemapping::AgX,
        ));
        if config.bloom {
            camera.insert(Bloom::NATURAL);
        } else {
            camera.remove::<Bloom>();
        }
        camera.remove::<(SolariLighting, Pathtracer)>();
        if !rt && config.raster_reflections.ssr {
            camera.insert((
                bevy::pbr::ScreenSpaceReflections {
                    min_perceptual_roughness: 0. ..0.001,
                    ..default()
                },
                bevy::core_pipeline::prepass::DepthPrepass,
                bevy::core_pipeline::prepass::DeferredPrepass,
                bevy::core_pipeline::prepass::MotionVectorPrepass,
            ));
        } else {
            camera.remove::<bevy::pbr::ScreenSpaceReflections>();
        }
        if rt {
            camera.insert(CameraMainTextureUsages::default().with(TextureUsages::STORAGE_BINDING));
            match config.ray_tracing {
                RayTracing::Realtime => {
                    let (restir, primary_di_samples, secondary_di_samples, max_bounces) =
                        match config.ray_tracing_quality {
                            RayTracingQuality::Performance => (false, 1, 1, 4),
                            RayTracingQuality::High => (true, 4, 2, 6),
                            RayTracingQuality::Ultra => (true, 8, 4, 8),
                        };
                    camera.insert(SolariLighting {
                        restir,
                        primary_di_samples,
                        secondary_di_samples,
                        max_bounces,
                        ..default()
                    });
                }
                RayTracing::Reference => {
                    camera.insert(Pathtracer {
                        reset: true,
                        denoise: config.path_tracing_denoise,
                        ..default()
                    });
                }
                _ => {}
            }
        }
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        {
            use bevy_framegen::{FrameGeneration, Technique, Upscaling, UpscalingQuality};
            use tdark_core::graphics::ReconstructionQuality as Q;
            camera.remove::<(Upscaling, FrameGeneration)>();
            let use_rr = rt
                && config.ray_tracing == RayTracing::Realtime
                && status.ray_reconstruction_available
                && matches!(
                    config.reconstruction,
                    Reconstruction::Auto | Reconstruction::Dlss
                );
            let use_native_sr = !use_rr
                && !reference
                && matches!(
                    config.reconstruction,
                    Reconstruction::Auto | Reconstruction::Dlss
                )
                && status.dlss_available
                && status.backend == "Vulkan"
                && cfg!(feature = "dlss-rr");
            #[cfg(all(feature = "dlss-rr", any(target_os = "windows", target_os = "linux")))]
            {
                use bevy::anti_alias::dlss::{
                    Dlss, DlssPerfQualityMode, DlssRayReconstructionFeature,
                    DlssSuperResolutionFeature,
                };
                camera.remove::<Dlss<DlssRayReconstructionFeature>>();
                camera.remove::<Dlss<DlssSuperResolutionFeature>>();
                let quality = match config.reconstruction_quality {
                    Q::NativeAa => DlssPerfQualityMode::Dlaa,
                    Q::Quality => DlssPerfQualityMode::Quality,
                    Q::Balanced => DlssPerfQualityMode::Balanced,
                    Q::Performance => DlssPerfQualityMode::Performance,
                    Q::UltraPerformance => DlssPerfQualityMode::UltraPerformance,
                };
                if use_rr {
                    camera.insert(Dlss::<DlssRayReconstructionFeature> {
                        perf_quality_mode: quality,
                        ..default()
                    });
                    status.upscaling_requested = format!(
                        "DLSS Ray Reconstruction · {:?}",
                        config.reconstruction_quality
                    );
                } else if use_native_sr {
                    camera.insert(Dlss::<DlssSuperResolutionFeature> {
                        perf_quality_mode: quality,
                        ..default()
                    });
                    status.upscaling_requested = format!(
                        "DLSS Super Resolution · {:?}",
                        config.reconstruction_quality
                    );
                }
            }
            let technique = |value| match value {
                Reconstruction::Dlss => Technique::Dlss,
                Reconstruction::Fsr => Technique::Fsr,
                _ => Technique::Auto,
            };
            if config.reconstruction != Reconstruction::Off
                && !use_rr
                && !use_native_sr
                && !reference
            {
                let requested = technique(config.reconstruction);
                if let Some(available) = support.upscaling(requested) {
                    camera.insert(Upscaling {
                        technique: requested,
                        quality: match config.reconstruction_quality {
                            Q::NativeAa => UpscalingQuality::NativeAa,
                            Q::Quality => UpscalingQuality::Quality,
                            Q::Balanced => UpscalingQuality::Balanced,
                            Q::Performance => UpscalingQuality::Performance,
                            Q::UltraPerformance => UpscalingQuality::UltraPerformance,
                        },
                        sharpness: config.sharpness,
                        reset: true,
                    });
                    status.upscaling_requested =
                        format!("{available:?} · {:?}", config.reconstruction_quality);
                } else {
                    status.note = "Reconstrução solicitada indisponível nesta GPU/driver/biblioteca. Renderização nativa mantida.".into();
                }
            }
            if state.standalone && config.frame_generation != Reconstruction::Off {
                let requested = technique(config.frame_generation);
                if let Some(available) = support.frame_generation(requested) {
                    camera.insert(FrameGeneration {
                        technique: requested,
                        multiplier: 2,
                        protect_ui: true,
                        reset: true,
                        ..default()
                    });
                    status.frame_generation_requested = format!("{available:?} 2×");
                } else {
                    status.note =
                        "Geração de quadros solicitada indisponível nesta GPU/driver/biblioteca."
                            .into();
                }
            }
        }
    }
}

/// Track temporal validity outside the one-shot graphics configuration system.
/// ReSTIR can reproject ordinary motion, but a camera cut, viewport resize, or
/// renderer setting change must clear reservoirs and the path-tracing buffer.
pub fn track_temporal_history(
    state: Res<EditorState>,
    mut history: ResMut<TemporalHistory>,
    mut status: ResMut<GraphicsStatus>,
    mut camera: Query<
        (
            &Camera,
            Option<&mut SolariLighting>,
            Option<&mut Pathtracer>,
        ),
        With<SceneCamera>,
    >,
) {
    let Some((camera, mut solari, mut pathtracer)) =
        camera.iter_mut().find(|(camera, _, _)| camera.is_active)
    else {
        return;
    };
    let Some(viewport) = camera.physical_viewport_size() else {
        return;
    };
    let config = state.settings.current.graphics.clone();
    // Solari consumes motion vectors for ordinary camera motion. Resetting on
    // every orbit/pan discards the reservoir each frame and appears as noise
    // while dragging. Only a viewport change or a renderer setting change is
    // a cut here; explicit settings application already resets the component.
    let cut = temporal_reset_required(
        history.viewport,
        history.settings.as_ref(),
        viewport,
        &config,
    );
    if cut {
        if let Some(ref mut lighting) = solari {
            lighting.reset = true;
        }
        if let Some(ref mut tracer) = pathtracer {
            tracer.reset = true;
        }
        history.resets = history.resets.saturating_add(1);
        status.temporal_history_resets = history.resets;
    }
    status.temporal_history_resets = history.resets;
    history.viewport = Some(viewport);
    history.settings = Some(config);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_camera_motion_does_not_reset_temporal_history() {
        let settings = GraphicsSettings::default();
        assert!(!temporal_reset_required(
            Some(UVec2::new(1280, 720)),
            Some(&settings),
            UVec2::new(1280, 720),
            &settings,
        ));
    }

    #[test]
    fn viewport_or_settings_change_resets_temporal_history() {
        let settings = GraphicsSettings::default();
        let mut changed = settings.clone();
        changed.exposure_ev100 += 1.;
        assert!(temporal_reset_required(
            Some(UVec2::new(1280, 720)),
            Some(&settings),
            UVec2::new(1920, 1080),
            &settings,
        ));
        assert!(temporal_reset_required(
            Some(UVec2::new(1280, 720)),
            Some(&settings),
            UVec2::new(1280, 720),
            &changed,
        ));
    }
}
